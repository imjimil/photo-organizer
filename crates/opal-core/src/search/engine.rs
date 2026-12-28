use std::collections::{HashMap, HashSet};

use super::filters::passes;
use super::mood::{mood_score, read_moods, MoodVectors};
use super::score::{says_all, word_gate, words_score, Signals, Spread, LITERAL, LOOK_SPREAD, STRONG, WORDS_SPREAD};
use super::{Kind, SearchMode, SearchPlan};
use crate::embed::{ImageTextEmbedder, TextEmbedder};
use crate::error::{Error, Result};
use crate::models::Ranking;
use crate::store::{FtsQuery, Store};
use crate::types::{ContentHash, ImageId, VecKind};

const DEPTH: usize = 100;
/// Filters/offline sources are applied after retrieval, so depth grows 4x per pass until enough hits survive.
/// 4096 is sqlite-vec's KNN ceiling.
const MAX_DEPTH: usize = 4096;
const EXACT_DEPTH: usize = 1000;
/// Vectors that stand for the library when asking what is ordinary in it.
const SAMPLE: usize = 2000;
/// Without a measured floor, words count when they stand out this many robust standard deviations.
const FLOOR_SIGMAS: f32 = 2.5;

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

/// What is ordinary in this library, which every score is measured against. Made when the search models load and
/// again after indexing: about 15 MB.
pub struct Baseline {
    ranking: Ranking,
    looks: Vec<Vec<f32>>,
    words: Vec<Vec<f32>>,
    moods: Vec<MoodRange>,
}

/// A mood as both models read it, and how much of it is ordinary here.
struct MoodRange {
    look: (Vec<f32>, Spread),
    words: (Vec<f32>, Spread),
}

impl Baseline {
    pub fn load(store: &Store, text: &dyn TextEmbedder, image_text: &dyn ImageTextEmbedder, ranking: Ranking) -> Result<Baseline> {
        let looks = store.sample_vectors(VecKind::Image, image_text.model_id(), SAMPLE)?;
        let words = store.sample_vectors(VecKind::TextQuote, text.model_id(), SAMPLE)?;
        let moods = if ranking.mood_floor.is_none() {
            vec![]
        } else {
            let v = MoodVectors::load(store, text, image_text)?;
            let look = v.look.into_iter().map(|m| (ordinary(&m, &looks, LOOK_SPREAD), m));
            let said = v.words.into_iter().map(|m| (ordinary(&m, &words, WORDS_SPREAD), m));
            look.zip(said).map(|((ls, l), (ws, w))| MoodRange { look: (l, ls), words: (w, ws) }).collect()
        };
        Ok(Baseline { ranking, looks, words, moods })
    }
}

/// Unit vectors' cosine similarity.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn ordinary(q: &[f32], sample: &[Vec<f32>], fallback: Spread) -> Spread {
    Spread::of(&sample.iter().map(|v| dot(q, v)).collect::<Vec<_>>(), fallback)
}

pub struct SearchEngine<'a> {
    pub store: &'a Store,
    pub text: &'a dyn TextEmbedder,
    pub image_text: &'a dyn ImageTextEmbedder,
    pub baseline: &'a Baseline,
}

/// What a query asks for, as the models read it.
struct Asked {
    look: Vec<f32>,
    look_spread: Spread,
    words: Vec<f32>,
    words_floor: f32,
    /// `(index, strength)`.
    moods: Vec<(usize, f32)>,
    /// Its words of three letters or more.
    literal: Vec<String>,
    /// Every video's best moment: `(seconds, cosine)`, and the same videos best first.
    moments: HashMap<ContentHash, (f64, f32)>,
    videos: Vec<ContentHash>,
}

/// What a photo's own words and vectors say about a query, kept between passes.
#[derive(Clone, Default)]
struct Scored {
    signals: Signals,
    kinds: MatchKinds,
    at: Option<f64>,
}

fn hashes<T>(list: Vec<(ContentHash, T)>) -> Vec<ContentHash> {
    list.into_iter().map(|x| x.0).collect()
}

impl SearchEngine<'_> {
    /// A model that has not indexed anything yet contributes nothing instead of failing the search.
    fn knn(&self, kind: VecKind, model_id: &str, q: &[f32], k: usize) -> Result<Vec<ContentHash>> {
        match self.store.knn(kind, model_id, q, k) {
            Ok(v) => Ok(hashes(v)),
            Err(Error::NotFound(_)) => Ok(vec![]),
            Err(e) => Err(e),
        }
    }

    fn ask(&self, meaning: &str) -> Result<Asked> {
        let (look, words) = (self.image_text.embed_text(meaning)?, self.text.embed_query(meaning)?);
        let Baseline { ranking, looks, words: said, moods } = self.baseline;
        let frames = self.store.frame_matches(self.image_text.model_id(), &look, usize::MAX)?;
        Ok(Asked {
            look_spread: ordinary(&look, looks, LOOK_SPREAD),
            words_floor: ranking.words_floor.unwrap_or_else(|| {
                let s = ordinary(&words, said, WORDS_SPREAD);
                s.median + FLOOR_SIGMAS * s.sigma
            }),
            moods: ranking.mood_floor.map_or(vec![], |f| read_moods(&words, &moods.iter().map(|m| m.words.0.clone()).collect::<Vec<_>>(), f)),
            literal: meaning.split_whitespace().filter(|w| w.chars().count() >= 3).map(String::from).collect(),
            videos: frames.iter().map(|f| f.0.clone()).collect(),
            moments: frames.into_iter().map(|(h, t, c)| (h, (t, c))).collect(),
            look,
            words,
        })
    }

    pub fn search(&self, plan: &SearchPlan, limit: usize) -> Result<Vec<Hit>> {
        if plan.mode == SearchMode::FilterOnly {
            return filter_only(self.store, plan, limit);
        }
        let asked = if plan.meaning_text.is_empty() { None } else { Some(self.ask(&plan.meaning_text)?) };
        let mut depth = DEPTH;
        // Neither a photo's score nor which of its files pass the filters changes with depth: each is worked out
        // once, not per pass.
        let (mut scored, mut passing) = (HashMap::new(), HashMap::new());
        loop {
            let (hits, exhausted) = self.retrieve(plan, asked.as_ref(), depth, &mut scored, &mut passing)?;
            if hits.len() >= limit || exhausted || depth >= MAX_DEPTH {
                return Ok(hits.into_iter().take(limit).collect());
            }
            depth = (depth * 4).min(MAX_DEPTH);
        }
    }

    /// One retrieval pass at `depth`: the photos nearest in any one reading, each then scored on all of them.
    /// `exhausted` means no list was cut off, so a deeper pass finds nothing new.
    fn retrieve(
        &self,
        plan: &SearchPlan,
        asked: Option<&Asked>,
        depth: usize,
        scored: &mut HashMap<ContentHash, Scored>,
        passing: &mut HashMap<ContentHash, Vec<(ImageId, String)>>,
    ) -> Result<(Vec<Hit>, bool)> {
        let exact_depth = EXACT_DEPTH.max(depth);
        let exact = if plan.exact_phrases.is_empty() && plan.include_words.is_empty() {
            vec![]
        } else {
            let q = FtsQuery { phrases: plan.exact_phrases.clone(), words: plan.include_words.clone(), any_word: false };
            hashes(self.store.fts(&q, exact_depth)?)
        };
        let mut lists = vec![];
        if let Some(a) = asked {
            let (look, words) = (self.image_text.model_id(), self.text.model_id());
            lists.push(self.knn(VecKind::Image, look, &a.look, depth)?);
            lists.push(self.knn(VecKind::TextQuote, words, &a.words, depth)?);
            lists.push(hashes(self.store.fts(&FtsQuery { words: a.literal.clone(), ..Default::default() }, depth)?));
            lists.push(a.videos.iter().take(depth).cloned().collect());
            for (m, _) in &a.moods {
                let m = &self.baseline.moods[*m];
                lists.push(self.knn(VecKind::Image, look, &m.look.0, depth)?);
                lists.push(self.knn(VecKind::TextQuote, words, &m.words.0, depth)?);
            }
        }
        let exhausted = exact.len() < exact_depth && lists.iter().all(|l| l.len() < depth);
        let exact: HashSet<ContentHash> = exact.into_iter().collect();
        let mut found = exact.clone();
        if plan.mode != SearchMode::Exact {
            found.extend(lists.into_iter().flatten());
        }
        if let Some(a) = asked {
            self.score(a, found.iter().filter(|h| !scored.contains_key(*h)).cloned().collect(), scored)?;
        }
        let mut hits = Vec::new();
        for h in found {
            if !passing.contains_key(&h) {
                let rows = self.passing(plan, &h)?;
                passing.insert(h.clone(), rows);
            }
            let Scored { signals, mut kinds, at } = scored.get(&h).cloned().unwrap_or_default();
            kinds.exact = exact.contains(&h);
            let (score, strong) = (signals.total(), kinds.exact || signals.total() >= STRONG);
            for (id, rel_path) in &passing[&h] {
                hits.push(Hit { image_id: id.clone(), content_hash: h.clone(), rel_path: rel_path.clone(), score, kinds: kinds.clone(), at, strong });
            }
        }
        // Exact matches first, then by score; the rest only keeps equal ones in a steady order.
        hits.sort_by(|a, b| b.kinds.exact.cmp(&a.kinds.exact).then(b.score.total_cmp(&a.score)).then_with(|| (&a.content_hash.0, &a.rel_path).cmp(&(&b.content_hash.0, &b.rel_path))));
        Ok((hits, exhausted))
    }

    /// Reads `photos` against everything `asked`, into `scored`.
    fn score(&self, asked: &Asked, photos: Vec<ContentHash>, scored: &mut HashMap<ContentHash, Scored>) -> Result<()> {
        let looks = self.store.vectors_of(VecKind::Image, self.image_text.model_id(), &photos)?;
        let said = self.store.vectors_of(VecKind::TextQuote, self.text.model_id(), &photos)?;
        for h in photos {
            let (look, words) = (looks.get(&h), said.get(&h));
            let text = self.store.ocr_text(&h)?.unwrap_or_default();
            let gate = word_gate(&text);
            let poster = look.map(|v| dot(v, &asked.look));
            let moment = asked.moments.get(&h).filter(|m| poster.is_none_or(|p| m.1 > p));
            let z = moment.map(|m| m.1).or(poster).map_or(0.0, |c| asked.look_spread.z(c));
            let literal = !asked.literal.is_empty() && (says_all(&text, &asked.literal) || says_all(&self.store.note(&h)?.unwrap_or_default(), &asked.literal));
            let meaning = words.map_or(0.0, |v| words_score(dot(v, &asked.words), asked.words_floor, gate));
            let felt = |(m, strength): &(usize, f32)| {
                let m = &self.baseline.moods[*m];
                let z = |v: Option<&Vec<f32>>, (q, s): &(Vec<f32>, Spread)| v.map_or(0.0, |v| s.z(dot(v, q)));
                mood_score(*strength, z(look, &m.look), z(words, &m.words), gate)
            };
            let mood = asked.moods.iter().map(felt).sum::<f32>();
            let kinds = MatchKinds { exact: false, fts: literal, text_vec: meaning > 0.0, image_vec: z >= 1.0, mood: mood > 0.0 };
            let signals = Signals { look: z, words: meaning + if literal { LITERAL } else { 0.0 }, mood };
            scored.insert(h, Scored { signals, kinds, at: moment.map(|m| m.0) });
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
