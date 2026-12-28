//! "Similar" for one image: neighbours by look (image vectors) and by meaning (text vectors), fused with RRF.
use super::{rrf, score::word_gate};
use crate::error::{Error, Result};
use crate::store::Store;
use crate::types::{ContentHash, VecKind};

const RRF_K: f32 = 60.0;
/// Extra neighbours fetched per list so invisible (offline/deleted) items can be dropped.
const SLACK: usize = 20;

/// Up to `k` visible images most like `h`, best first, never `h` itself. Uses stored vectors only, so no
/// model has to be loaded. Images without vectors yet have no neighbours.
pub fn similar(store: &Store, text_model: &str, image_model: &str, h: &ContentHash, k: usize) -> Result<Vec<(ContentHash, f32)>> {
    // A few stray words (a sign, a logo) say nothing about what a photo is like.
    let speaks = |h: &ContentHash| -> Result<bool> { Ok(word_gate(&store.ocr_text(h)?.unwrap_or_default()) > 0.0) };
    let mut lists = Vec::new();
    for (kind, model) in [(VecKind::Image, image_model), (VecKind::TextQuote, text_model)] {
        let by_words = kind == VecKind::TextQuote;
        if by_words && !speaks(h)? {
            continue;
        }
        let Some(v) = store.vector(kind, model, h)? else { continue };
        match store.knn(kind, model, &v, k + SLACK) {
            Ok(n) => {
                let mut near = Vec::with_capacity(n.len());
                for (c, _) in n {
                    if !by_words || speaks(&c)? {
                        near.push(c);
                    }
                }
                lists.push((1.0, near));
            }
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
