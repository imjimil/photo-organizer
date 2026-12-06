//! "Similar" for one image: neighbours by look (image vectors) and by meaning (text vectors), fused with RRF.
use super::rrf;
use crate::error::{Error, Result};
use crate::store::Store;
use crate::types::{ContentHash, VecKind};

const RRF_K: f32 = 60.0;
/// Extra neighbours fetched per list so invisible (offline/deleted) items can be dropped.
const SLACK: usize = 20;

/// Up to `k` visible images most like `h`, best first, never `h` itself. Uses stored vectors only, so no
/// model has to be loaded. Images without vectors yet have no neighbours.
pub fn similar(store: &Store, text_model: &str, image_model: &str, h: &ContentHash, k: usize) -> Result<Vec<(ContentHash, f32)>> {
    let mut lists = Vec::new();
    for (kind, model) in [(VecKind::Image, image_model), (VecKind::TextQuote, text_model)] {
        let Some(v) = store.vector(kind, model, h)? else { continue };
        match store.knn(kind, model, &v, k + SLACK) {
            Ok(n) => lists.push((1.0, n.into_iter().map(|x| x.0).collect::<Vec<_>>())),
            Err(Error::NotFound(_)) => {}
            Err(e) => return Err(e),
        }
    }
    if lists.is_empty() {
        return Ok(vec![]);
    }
    let visible = store.visible_hashes()?;
    Ok(rrf(&lists, RRF_K).into_iter().filter(|(c, _)| c != h && visible.contains(c)).take(k).collect())
}
