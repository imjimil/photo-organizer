//! Search-quality evaluation: nDCG@10, Recall@20, MRR, and how right and complete the strong matches are, over `eval/queries.yaml` + `eval/labels.jsonl`.

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::search::{parse, SearchEngine};

/// Allowed drop in mean nDCG@10 before the run counts as a regression.
pub const MAX_NDCG_DROP: f64 = 0.02;

#[derive(Clone, Debug, Deserialize)]
pub struct EvalQuery {
    pub id: String,
    pub text: String,
    pub kind: String,
}

#[derive(Deserialize)]
struct Label {
    query_id: String,
    rel_path: String,
    relevant: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QueryScore {
    pub id: String,
    pub kind: String,
    pub ndcg10: f64,
    pub recall20: f64,
    pub mrr: f64,
    pub ms: f64,
    /// Photos shown without asking for weaker matches, how many of those are labelled right, and how many are right at all.
    #[serde(default)]
    pub shown: usize,
    #[serde(default)]
    pub shown_right: usize,
    #[serde(default)]
    pub right: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EvalReport {
    pub per_query: Vec<QueryScore>,
    pub mean_ndcg10: f64,
    pub mean_recall20: f64,
    pub mean_mrr: f64,
    pub p95_ms: f64,
    /// Of everything shown, the share that is right; and of everything right, the share shown.
    #[serde(default)]
    pub shown_precision: f64,
    #[serde(default)]
    pub shown_recall: f64,
}

fn dcg(gains: impl Iterator<Item = u8>) -> f64 {
    gains.enumerate().map(|(i, g)| (2f64.powi(g as i32) - 1.0) / (i as f64 + 2.0).log2()).sum()
}

pub fn ndcg_at(k: usize, ranked: &[String], gains: &HashMap<String, u8>) -> f64 {
    let actual = dcg(ranked.iter().take(k).map(|r| *gains.get(r).unwrap_or(&0)));
    let mut ideal: Vec<u8> = gains.values().copied().collect();
    ideal.sort_unstable_by(|a, b| b.cmp(a));
    let best = dcg(ideal.into_iter().take(k));
    if best == 0.0 {
        0.0
    } else {
        actual / best
    }
}

pub fn recall_at(k: usize, ranked: &[String], gains: &HashMap<String, u8>) -> f64 {
    let relevant = gains.values().filter(|&&g| g >= 1).count();
    if relevant == 0 {
        return 0.0;
    }
    ranked.iter().take(k).filter(|r| gains.get(*r).is_some_and(|&g| g >= 1)).count() as f64 / relevant as f64
}

pub fn mrr(ranked: &[String], gains: &HashMap<String, u8>) -> f64 {
    ranked.iter().position(|r| gains.get(r).is_some_and(|&g| g >= 1)).map_or(0.0, |i| 1.0 / (i as f64 + 1.0))
}

pub fn regressed(current: f64, baseline: f64) -> bool {
    current < baseline - MAX_NDCG_DROP
}

pub fn load_queries(eval_dir: &Path) -> Result<Vec<EvalQuery>> {
    let text = std::fs::read_to_string(eval_dir.join("queries.yaml"))?;
    serde_yaml::from_str(&text).map_err(|e| Error::InvalidInput(format!("queries.yaml: {e}")))
}

/// `query_id → rel_path → gain`.
pub fn load_labels(eval_dir: &Path) -> Result<HashMap<String, HashMap<String, u8>>> {
    let mut out: HashMap<String, HashMap<String, u8>> = HashMap::new();
    for line in std::fs::read_to_string(eval_dir.join("labels.jsonl"))?.lines().filter(|l| !l.trim().is_empty()) {
        let l: Label = serde_json::from_str(line).map_err(|e| Error::InvalidInput(format!("labels.jsonl: {e}")))?;
        out.entry(l.query_id).or_default().insert(l.rel_path, l.relevant);
    }
    Ok(out)
}

/// Each hit is the set of identical copies of one file. Labels name one path, so a hit counts as its
/// best-labelled copy, and later hits for the same content are dropped (no double credit).
pub fn collapse_copies(hits: Vec<Vec<String>>, g: &HashMap<String, u8>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    hits.into_iter()
        .filter_map(|copies| {
            let mut key = copies.clone();
            key.sort();
            let best = copies.into_iter().max_by_key(|p| g.get(p).copied().unwrap_or(0))?;
            seen.insert(key).then_some(best)
        })
        .collect()
}

pub fn run_eval(engine: &SearchEngine, queries: &[EvalQuery], labels: &HashMap<String, HashMap<String, u8>>) -> Result<EvalReport> {
    let empty = HashMap::new();
    let mut per_query = Vec::new();
    for q in queries {
        let start = Instant::now();
        let hits = engine.search(&parse(&q.text), 300)?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let g = labels.get(&q.id).unwrap_or(&empty);
        let mut groups = Vec::with_capacity(hits.len());
        let mut strong = 0; // the strong ones come first
        for h in hits {
            strong += usize::from(h.strong);
            let copies: Vec<String> = engine.store.images_for_hash(&h.content_hash)?.into_iter().map(|r| r.file.rel_path).collect();
            groups.push(if copies.is_empty() { vec![h.rel_path] } else { copies });
        }
        let is_right = |p: &&String| g.get(*p).is_some_and(|&x| x >= 1);
        let shown = collapse_copies(groups[..strong].to_vec(), g);
        let (shown_right, right) = (shown.iter().filter(is_right).count(), g.values().filter(|&&x| x >= 1).count());
        let ranked = collapse_copies(groups, g);
        per_query.push(QueryScore { id: q.id.clone(), kind: q.kind.clone(), ndcg10: ndcg_at(10, &ranked, g), recall20: recall_at(20, &ranked, g), mrr: mrr(&ranked, g), ms, shown: shown.len(), shown_right, right });
    }
    let mean = |f: fn(&QueryScore) -> f64| per_query.iter().map(f).sum::<f64>() / per_query.len().max(1) as f64;
    let mut times: Vec<f64> = per_query.iter().map(|q| q.ms).collect();
    times.sort_by(f64::total_cmp);
    let p95_ms = times.get(((times.len() as f64 * 0.95).ceil() as usize).saturating_sub(1)).copied().unwrap_or(0.0);
    let sum = |f: fn(&QueryScore) -> usize| per_query.iter().map(f).sum::<usize>() as f64;
    let right = sum(|q| q.shown_right);
    Ok(EvalReport { shown_precision: right / sum(|q| q.shown).max(1.0), shown_recall: right / sum(|q| q.right).max(1.0), mean_ndcg10: mean(|q| q.ndcg10), mean_recall20: mean(|q| q.recall20), mean_mrr: mean(|q| q.mrr), p95_ms, per_query })
}
