//! How well a photo answers a query, on one scale: how it looks, what its words mean and how it feels, each
//! measured against what is ordinary in this library. The constants come from the measurements in
//! `docs/superpowers/specs/2026-12-27-opal-redesign-design.md`.

/// A score that makes a match worth showing first (precision 0.72, recall 0.49 on 2,000 everyday photos: `opal-eval` prints both).
pub const STRONG: f32 = 4.0;
/// The same for a photo whose words are about what was asked (`MEANS` above the floor). The best quote about grief
/// gets 3.2 for its meaning, so held to [`STRONG`] a quote needed a picture of grief too: two in three right ones
/// were left out of 48 searches (recall 0.33, now 0.48).
const STRONG_WORDS: f32 = 3.0;
const MEANS: f32 = 0.05;
/// Below this a photo is no match at all: nearly every photo is a little above zero for any query.
pub const WEAK: f32 = 1.5;

/// What the shipped image model gives an ordinary photo; stands in where a library is too small to say.
pub const LOOK_SPREAD: Spread = Spread { median: 0.01, sigma: 0.025 };
/// The same for the shipped text model.
pub const WORDS_SPREAD: Spread = Spread { median: 0.13, sigma: 0.05 };

/// Fewer cosines than this say nothing about what is ordinary.
const MIN_SAMPLE: usize = 50;
const MIN_SIGMA: f32 = 0.01;
/// Points per unit of cosine above the floor.
const WORDS_WEIGHT: f32 = 10.0;

/// The ordinary range of one signal: its median and its robust standard deviation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub median: f32,
    pub sigma: f32,
}

impl Spread {
    /// `fallback` when there are too few cosines to tell.
    pub fn of(cosines: &[f32], fallback: Spread) -> Spread {
        if cosines.len() < MIN_SAMPLE {
            return fallback;
        }
        let median = middle(cosines.to_vec());
        let mad = middle(cosines.iter().map(|c| (c - median).abs()).collect());
        Spread { median, sigma: (1.4826 * mad).max(MIN_SIGMA) }
    }

    pub fn z(&self, cosine: f32) -> f32 {
        (cosine - self.median) / self.sigma
    }
}

fn middle(mut v: Vec<f32>) -> f32 {
    let i = v.len() / 2;
    *v.select_nth_unstable_by(i, f32::total_cmp).1
}

/// How much a photo's text counts, 0 to 1: nothing up to three words (a shop sign), fully from fifteen (a quote).
pub fn word_gate(text: &str) -> f32 {
    let words = text.split_whitespace().filter(|t| t.chars().filter(|c| c.is_alphabetic() && !unspaced(*c)).count() >= 3).count();
    let unspaced = text.chars().filter(|c| c.is_alphabetic() && unspaced(*c)).count() / 2;
    (((words + unspaced) as f32 - 3.0) / 12.0).clamp(0.0, 1.0)
}

/// Scripts written without spaces between words: Thai, Lao, Burmese, Khmer, kana and Chinese characters.
fn unspaced(c: char) -> bool {
    matches!(c, '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}' | '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{20000}'..='\u{3FFFF}')
}

/// Whether a text's cosine says it is about the query, and it has words enough to say so.
pub fn means(cosine: f32, floor: f32, gate: f32) -> bool {
    gate > 0.0 && cosine >= floor + MEANS
}

pub fn words_score(cosine: f32, floor: f32, gate: f32) -> f32 {
    WORDS_WEIGHT * (cosine - floor).max(0.0) * gate
}

/// What it's worth to say every word that was asked for ("starbucks" on a sign). Always a strong match
/// ([`Signals::strong`]), but less than a photo of the thing itself: a quote with "car" in it came before the cars.
pub const LITERAL: f32 = 3.0;

/// The words of a query worth finding as they are: three letters or more, split as [`says_all`] splits a photo's text.
pub fn literal_words(query: &str) -> Vec<String> {
    query.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 3).map(String::from).collect()
}

/// Whether `text` holds every one of `words` as a whole word, whatever its case.
pub fn says_all(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    let there: std::collections::HashSet<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
    words.iter().map(|w| w.to_lowercase()).all(|w| if w.chars().any(unspaced) { text.contains(&w) } else { there.contains(w.as_str()) })
}

/// What each reading adds to a photo's score.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signals {
    pub look: f32,
    pub words: f32,
    pub mood: f32,
    /// Its words are about what was asked.
    pub means: bool,
    /// Its words, or the user's note on it, hold every word that was asked for.
    pub says: bool,
}

impl Signals {
    pub fn strong(&self) -> bool {
        self.says || self.total() >= if self.means { STRONG_WORDS } else { STRONG }
    }

    pub fn total(&self) -> f32 {
        self.look + self.words + self.mood
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_is_median_and_mad() {
        let v: Vec<f32> = (0..101).map(|i| i as f32 / 100.0).collect();
        let s = Spread::of(&v, LOOK_SPREAD);
        assert!((s.median - 0.5).abs() < 1e-6 && (s.sigma - 1.4826 * 0.25).abs() < 1e-4);
    }

    #[test]
    fn small_or_flat_libraries_stay_finite() {
        assert_eq!(Spread::of(&[0.3; 49], LOOK_SPREAD), LOOK_SPREAD);
        assert_eq!(Spread::of(&[], LOOK_SPREAD), LOOK_SPREAD);
        let flat = Spread::of(&[0.3; 200], LOOK_SPREAD);
        assert!(flat.sigma >= 0.01 && flat.z(0.31).is_finite());
    }

    #[test]
    fn a_sign_has_no_vote_and_a_quote_has_a_full_one() {
        assert_eq!(word_gate("STOP"), 0.0);
        assert_eq!(word_gate("12 34 ab cd ef gh"), 0.0);
        assert_eq!(word_gate(&"grief ".repeat(9)), 0.5);
        assert_eq!(word_gate(&"grief ".repeat(40)), 1.0);
        assert_eq!(word_gate(&"悲しみは残る".repeat(6)), 1.0);
    }

    #[test]
    fn saying_a_word_means_the_whole_word() {
        let words = |q: &str| q.split(' ').map(String::from).collect::<Vec<_>>();
        assert!(says_all("Starbucks, COFFEE & tea", &words("coffee starbucks")));
        assert!(!says_all("Department of Education", &words("cat")));
        assert!(says_all("朝の静かな海辺", &words("静かな")));
    }

    #[test]
    fn a_quote_is_strong_on_its_meaning_and_a_picture_needs_more() {
        let quote = Signals { look: 0.2, words: 3.0, means: true, ..Default::default() };
        assert!(quote.strong());
        assert!(!Signals { look: 3.2, ..Default::default() }.strong());
        assert!(Signals { look: 4.0, ..Default::default() }.strong());
        assert!(Signals { says: true, ..Default::default() }.strong());
        assert!(!means(0.29, 0.25, 1.0) && !means(0.5, 0.25, 0.0) && means(0.31, 0.25, 0.1));
    }

    #[test]
    fn words_count_only_above_their_floor() {
        assert_eq!(words_score(0.20, 0.25, 1.0), 0.0);
        assert!((words_score(0.45, 0.25, 1.0) - 2.0).abs() < 1e-5);
        assert!((words_score(0.45, 0.25, 0.5) - 1.0).abs() < 1e-5);
    }
}
