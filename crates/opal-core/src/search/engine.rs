use std::collections::HashMap;

use super::filters::passes;
use super::mood::{mood_score, read_moods, MoodVectors};
use super::score::{says_all, words_score, Signals, Spread, LITERAL, LOOK_SPREAD, STRONG, WORDS_SPREAD};
use super::{Kind, SearchMode, SearchPlan};
use crate::embed::{ImageTextEmbedder, TextEmbedder};
use crate::error::Result;
use crate::models::Ranking;
use crate::store::{FtsQuery, Store};
use crate::types::{ContentHash, ImageId, VecKind};

const EXACT_DEPTH: usize = 1000;
/// Without a measured floor, words count when they stand out this many robust standard deviations.
const FLOOR_SIGMAS: f32 = 2.5;
// shortcut: a filter is checked photo by photo, best match first, this far down; a rare filter in a library of
// hundreds of thousands could miss its weakest matches. Filter in SQL first if that ever shows.
const MAX_CHECKED: usize = 10_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchKinds {
    pub exact: bool,
    pub fts: bool,
    pub text_vec: bool,
    pub image_vec: bool,
    pub mood: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub image_id: ImageId,
    pub content_hash: ContentHash,
    pub rel_path: String,
    pub score: f32,
    pub kinds: MatchKinds,
    /// For a video found by one of its moments: that moment, in seconds.
    pub at: Option<f64>,
    /// A match worth showing first; the others are the closest there is.
    pub strong: bool,
}

/// How to rank with the loaded models: the pack's floors, and the moods as its models read them.
pub struct Tuning {
    ranking: Ranking,
    moods: MoodVectors,
}

impl Tuning {
    pub fn load(store: &Store, text: &dyn TextEmbedder, image_text: &dyn ImageTextEmbedder, ranking: Ranking) -> Result<Tuning> {
        let moods = if ranking.mood_floor.is_some() { MoodVectors::load(store, text, image_text)? } else { MoodVectors { look: vec![], words: vec![] } };
        Ok(Tuning { ranking, moods })
    }
}

pub struct SearchEngine<'a> {
    pub store: &'a Store,
    pub text: &'a dyn TextEmbedder,
    pub image_text: &'a dyn ImageTextEmbedder,
    pub tuning: &'a Tuning,
}

/// One photo against the query.
struct Candidate {
    /// `hashes.id`.
    id: i64,
    signals: Signals,
    kinds: MatchKinds,
    at: Option<f64>,
    /// Its place among the exact matches.
    exact: usize,
}

/// Every photo that has been read, each once.
#[derive(Default)]
struct Candidates {
    all: Vec<Candidate>,
    rows: HashMap<i64, usize>,
}

impl Candidates {
    fn of(&mut self, id: i64) -> &mut Candidate {
        let i = *self.rows.entry(id).or_insert_with(|| {
            self.all.push(Candidate { id, signals: Signals::default(), kinds: MatchKinds::default(), at: None, exact: usize::MAX });
            self.all.len() - 1
        });
        &mut self.all[i]
    }
}

/// How far each photo stands out: its cosines, and what is ordinary among them.
fn standing(cosines: Vec<f32>, fallback: Spread) -> (Vec<f32>, Spread) {
    let s = Spread::of(&cosines, fallback);
    (cosines, s)
}

fn hashes<T>(list: Vec<(ContentHash, T)>) -> Vec<ContentHash> {
    list.into_iter().map(|x| x.0).collect()
}

impl SearchEngine<'_> {
    pub fn search(&self, plan: &SearchPlan, limit: usize) -> Result<Vec<Hit>> {
        if plan.mode == SearchMode::FilterOnly {
            return filter_only(self.store, plan, limit);
        }
        let mut found = Candidates::default();
        if !plan.exact_phrases.is_empty() || !plan.include_words.is_empty() {
            let q = FtsQuery { phrases: plan.exact_phrases.clone(), words: plan.include_words.clone(), any_word: false };
            let exact = hashes(self.store.fts(&q, EXACT_DEPTH)?);
            let ids = self.store.ids_of(&exact)?;
            for (i, id) in exact.iter().filter_map(|h| ids.get(h)).enumerate() {
                let c = found.of(*id);
                (c.kinds.exact, c.exact) = (true, i);
            }
        }
        if !plan.meaning_text.is_empty() {
            self.score(&plan.meaning_text, &mut found)?;
        }
        let mut all = found.all;
        if plan.mode == SearchMode::Exact {
            all.retain(|c| c.kinds.exact);
        }
        // Exact matches first, then by score; the rest only keeps equal ones in a steady order.
        all.sort_unstable_by(|a, b| b.kinds.exact.cmp(&a.kinds.exact).then(b.signals.total().total_cmp(&a.signals.total())).then(a.exact.cmp(&b.exact)).then(a.id.cmp(&b.id)));
        let mut hits = Vec::new();
        for c in all.into_iter().take(MAX_CHECKED) {
            let Some(h) = self.store.hash_of(c.id)? else { continue };
            let score = c.signals.total();
            for (image_id, rel_path) in self.passing(plan, &h)? {
                hits.push(Hit { image_id, content_hash: h.clone(), rel_path, score, kinds: c.kinds.clone(), at: c.at, strong: c.kinds.exact || score >= STRONG });
            }
            if hits.len() >= limit {
                break;
            }
        }
        hits.truncate(limit);
        Ok(hits)
    }

    /// Measures every photo against what `meaning` looks like, means and feels like.
    fn score(&self, meaning: &str, found: &mut Candidates) -> Result<()> {
        let (look, words) = (self.image_text.embed_text(meaning)?, self.text.embed_query(meaning)?);
        let Tuning { ranking, moods } = self.tuning;
        let felt = ranking.mood_floor.map_or(vec![], |f| read_moods(&words, &moods.words, f));

        // A video by its poster or its best moment, whichever is closer.
        let frames = self.store.frame_matches(self.image_text.model_id(), &look, usize::MAX)?;
        let ids = self.store.ids_of(&frames.iter().map(|f| f.0.clone()).collect::<Vec<_>>())?;
        let mut moments: HashMap<i64, (f64, f32)> = frames.into_iter().filter_map(|(h, t, c)| Some((*ids.get(&h)?, (t, c)))).collect();

        let looks = self.store.matrix(VecKind::Image, self.image_text.model_id())?;
        let looks = looks.read().unwrap_or_else(|p| p.into_inner());
        let (cosines, spread) = standing(looks.cosines(&look), LOOK_SPREAD);
        let seen = |c: &mut Candidate, cosine: Option<f32>, moment: Option<(f64, f32)>| {
            let moment = moment.filter(|m| cosine.is_none_or(|p| m.1 > p));
            let Some(cosine) = moment.map(|m| m.1).or(cosine) else { return };
            c.at = moment.map(|m| m.0);
            c.signals.look = spread.z(cosine);
            c.kinds.image_vec = c.signals.look >= 1.0;
        };
        for (id, cosine) in looks.ids().iter().zip(cosines) {
            seen(found.of(*id), Some(cosine), moments.remove(id));
        }
        for (id, m) in moments {
            seen(found.of(id), None, Some(m));
        }

        let said = self.store.matrix(VecKind::TextQuote, self.text.model_id())?;
        let said = said.read().unwrap_or_else(|p| p.into_inner());
        let (cosines, spread) = standing(said.cosines(&words), WORDS_SPREAD);
        let floor = ranking.words_floor.unwrap_or(spread.median + FLOOR_SIGMAS * spread.sigma);
        for (row, (id, cosine)) in said.ids().iter().zip(cosines).enumerate() {
            let c = found.of(*id);
            c.signals.words = words_score(cosine, floor, said.gate(row));
            c.kinds.text_vec = c.signals.words > 0.0;
        }

        for (m, strength) in felt {
            let (look_cos, look_spread) = standing(looks.cosines(&moods.look[m]), LOOK_SPREAD);
            let (word_cos, word_spread) = standing(said.cosines(&moods.words[m]), WORDS_SPREAD);
            for c in &mut found.all {
                let z_look = looks.row(c.id).map_or(0.0, |r| look_spread.z(look_cos[r]));
                let (z_words, gate) = said.row(c.id).map_or((0.0, 0.0), |r| (word_spread.z(word_cos[r]), said.gate(r)));
                c.signals.mood += mood_score(strength, z_look, z_words, gate);
                c.kinds.mood = c.signals.mood > 0.0;
            }
        }
        drop((looks, said));

        // The words themselves: the index finds them anywhere in the text, `says_all` keeps whole words.
        let literal: Vec<String> = meaning.split_whitespace().filter(|w| w.chars().count() >= 3).map(String::from).collect();
        let near = hashes(self.store.fts(&FtsQuery { words: literal.clone(), ..Default::default() }, EXACT_DEPTH)?);
        let ids = self.store.ids_of(&near)?;
        for (h, id) in &ids {
            if says_all(&self.store.ocr_text(h)?.unwrap_or_default(), &literal) || says_all(&self.store.note(h)?.unwrap_or_default(), &literal) {
                let c = found.of(*id);
                c.kinds.fts = true;
                c.signals.words += LITERAL;
            }
        }
        Ok(())
    }

    /// The visible files of `h` that pass the plan's filters: `(id, path in its source)`.
    fn passing(&self, plan: &SearchPlan, h: &ContentHash) -> Result<Vec<(ImageId, String)>> {
        let ocr = self.store.ocr_text(h)?.unwrap_or_default();
        let facts = if plan.camera.is_some() || plan.place.is_some() { self.store.facts(h)? } else { None };
        let tags = if plan.tags.is_empty() { vec![] } else { self.store.tags_for(h)? };
        let people = if plan.people.is_empty() { vec![] } else { self.store.people_in(h)? };
        let pet = plan.kinds.contains(&Kind::Pet) && self.store.pet_of(h)?.is_some();
        let rows = self.store.images_for_hash(h)?.into_iter().filter(|r| passes(plan, r, &ocr, facts.as_ref(), &tags, &people, pet));
        Ok(rows.map(|r| (r.id, r.file.rel_path)).collect())
    }
}

/// A query with only filters ("videos from 2019"): every row that passes, newest first. Needs no models.
pub fn filter_only(store: &Store, plan: &SearchPlan, limit: usize) -> Result<Vec<Hit>> {
    let mut ocr_cache: HashMap<ContentHash, String> = HashMap::new();
    let mut hits = Vec::new();
    for row in store.recent_images(usize::MAX)? {
        let h = row.file.content_hash.clone();
        if !ocr_cache.contains_key(&h) {
            let text = store.ocr_text(&h)?.unwrap_or_default();
            ocr_cache.insert(h.clone(), text);
        }
        let facts = if plan.camera.is_some() || plan.place.is_some() { store.facts(&h)? } else { None };
        let tags = if plan.tags.is_empty() { vec![] } else { store.tags_for(&h)? };
        let people = if plan.people.is_empty() { vec![] } else { store.people_in(&h)? };
        let pet = plan.kinds.contains(&Kind::Pet) && store.pet_of(&h)?.is_some();
        if passes(plan, &row, &ocr_cache[&h], facts.as_ref(), &tags, &people, pet) {
            hits.push(Hit { image_id: row.id, content_hash: h, rel_path: row.file.rel_path, score: 0.0, kinds: MatchKinds::default(), at: None, strong: true });
            if hits.len() == limit {
                break;
            }
        }
    }
    Ok(hits)
}
