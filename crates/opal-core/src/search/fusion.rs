use std::collections::HashMap;
use std::hash::Hash;

/// Reciprocal Rank Fusion: `score = Σ weight / (k + rank)`, ranks from 1. Best first; ties keep first-seen order.
pub fn rrf<T: Clone + Eq + Hash>(lists: &[(f32, Vec<T>)], k: f32) -> Vec<(T, f32)> {
    let mut scores: HashMap<T, (f32, usize)> = HashMap::new();
    let mut order = 0;
    for (w, list) in lists {
        for (rank, item) in list.iter().enumerate() {
            let e = scores.entry(item.clone()).or_insert_with(|| {
                order += 1;
                (0.0, order)
            });
            e.0 += w / (k + rank as f32 + 1.0);
        }
    }
    let mut out: Vec<_> = scores.into_iter().collect();
    out.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0).then(a.1 .1.cmp(&b.1 .1)));
    out.into_iter().map(|(t, (s, _))| (t, s)).collect()
}
