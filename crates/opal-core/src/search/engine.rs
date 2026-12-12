use std::collections::{HashMap, HashSet};

use super::filters::passes;
use super::{rrf, Kind, SearchMode, SearchPlan};
use crate::embed::{ImageTextEmbedder, TextEmbedder};
use crate::error::{Error, Result};
use crate::models::FusionWeights;
use crate::store::{FtsQuery, Store};
use crate::types::{ContentHash, ImageId, VecKind};

const DEPTH: usize = 100;
/// Filters/offline sources are applied after retrieval, so depth grows 4x per pass until enough hits survive.
/// 4096 is sqlite-vec's KNN ceiling.
const MAX_DEPTH: usize = 4096;
const EXACT_DEPTH: usize = 1000;
const RRF_K: f32 = 60.0;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchKinds {
    pub exact: bool,
    pub fts: bool,
    pub text_vec: bool,
    pub image_vec: bool,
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
}

pub struct SearchEngine<'a> {
    pub store: &'a Store,
    pub text: &'a dyn TextEmbedder,
    pub image_text: &'a dyn ImageTextEmbedder,
    pub weights: FusionWeights,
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

    /// What looks like `q`: photos by their vector, videos by their poster or their best moment, whichever is
    /// closer; a video's winning moment goes into `moments`.
    fn looks(&self, q: &[f32], k: usize, moments: &mut HashMap<ContentHash, f64>) -> Result<Vec<ContentHash>> {
        let model = self.image_text.model_id();
        let mut all: Vec<(ContentHash, f32, Option<f64>)> = match self.store.knn(VecKind::Image, model, q, k) {
            Ok(v) => v.into_iter().map(|(h, s)| (h, s, None)).collect(),
            Err(Error::NotFound(_)) => vec![],
            Err(e) => return Err(e),
        };
        all.extend(self.store.frame_matches(model, q, k)?.into_iter().map(|(h, t, s)| (h, s, Some(t))));
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (h, _, t) in all {
            if seen.insert(h.clone()) {
                if let Some(t) = t {
                    moments.insert(h.clone(), t);
                }
                out.push(h);
            }
        }
        out.truncate(k);
        Ok(out)
    }

    pub fn search(&self, plan: &SearchPlan, limit: usize) -> Result<Vec<Hit>> {
        if plan.mode == SearchMode::FilterOnly {
            return filter_only(self.store, plan, limit);
        }
        let vectors = if plan.meaning_text.is_empty() {
            None
        } else {
            Some((self.text.embed_query(&plan.meaning_text)?, self.image_text.embed_text(&plan.meaning_text)?))
        };
        let mut depth = DEPTH;
        // Which files of a content pass the filters does not change with depth: each is checked once, not per pass.
        let mut passing = HashMap::new();
        loop {
            let (hits, exhausted) = self.retrieve(plan, vectors.as_ref(), depth, &mut passing)?;
            if hits.len() >= limit || exhausted || depth >= MAX_DEPTH {
                return Ok(hits.into_iter().take(limit).collect());
            }
            depth = (depth * 4).min(MAX_DEPTH);
        }
    }

    /// One retrieval pass at `depth`; `exhausted` means no list was cut off, so a deeper pass finds nothing new.
    fn retrieve(
        &self,
        plan: &SearchPlan,
        vectors: Option<&(Vec<f32>, Vec<f32>)>,
        depth: usize,
        passing: &mut HashMap<ContentHash, Vec<(ImageId, String)>>,
    ) -> Result<(Vec<Hit>, bool)> {
        let exact_depth = EXACT_DEPTH.max(depth);
        let exact = if plan.exact_phrases.is_empty() && plan.include_words.is_empty() {
            vec![]
        } else {
            let q = FtsQuery { phrases: plan.exact_phrases.clone(), words: plan.include_words.clone(), any_word: false };
            hashes(self.store.fts(&q, exact_depth)?)
        };
        let (mut fts, mut text_vec, mut image_vec) = (vec![], vec![], vec![]);
        let mut moments: HashMap<ContentHash, f64> = HashMap::new();
        if let Some((tq, iq)) = vectors {
            let words = plan.meaning_text.split_whitespace().filter(|w| w.chars().count() >= 3).map(String::from).collect();
            fts = hashes(self.store.fts(&FtsQuery { words, any_word: true, ..Default::default() }, depth)?);
            text_vec = self.knn(VecKind::TextQuote, self.text.model_id(), tq, depth)?;
            image_vec = self.looks(iq, depth, &mut moments)?;
        }
        let exhausted = exact.len() < exact_depth && [&fts, &text_vec, &image_vec].iter().all(|l| l.len() < depth);
        let w = self.weights;
        let fused = rrf(
            &[(w.w_fts, exact.clone()), (w.w_fts, fts.clone()), (w.w_text_vec, text_vec.clone()), (w.w_image_vec, image_vec.clone())],
            RRF_K,
        );
        let sets: [HashSet<&ContentHash>; 4] = [&exact, &fts, &text_vec, &image_vec].map(|l| l.iter().collect());
        let mut hits = Vec::new();
        for (h, score) in fused {
            let kinds = MatchKinds { exact: sets[0].contains(&h), fts: sets[1].contains(&h), text_vec: sets[2].contains(&h), image_vec: sets[3].contains(&h) };
            if plan.mode == SearchMode::Exact && !kinds.exact {
                continue;
            }
            if !passing.contains_key(&h) {
                let rows = self.passing(plan, &h)?;
                passing.insert(h.clone(), rows);
            }
            for (id, rel_path) in &passing[&h] {
                hits.push(Hit { image_id: id.clone(), content_hash: h.clone(), rel_path: rel_path.clone(), score, kinds: kinds.clone(), at: moments.get(&h).copied() });
            }
        }
        hits.sort_by_key(|h| !h.kinds.exact); // stable: exact matches first, fused order within
        Ok((hits, exhausted))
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
            hits.push(Hit { image_id: row.id, content_hash: h, rel_path: row.file.rel_path, score: 0.0, kinds: MatchKinds::default(), at: None });
            if hits.len() == limit {
                break;
            }
        }
    }
    Ok(hits)
}
