//! Reading YuNet's output: per stride, a grid of cells, each with a face score (class × objectness), a box
//! (offset from the cell, log size) and five landmarks (eyes, nose tip, mouth corners), as OpenCV decodes them.

/// A face found in the detector's input, in its pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Detection {
    /// `[x, y, w, h]`.
    pub rect: [f32; 4],
    /// Right eye, left eye, nose tip, right and left mouth corner (the subject's right is the picture's left).
    pub landmarks: [[f32; 2]; 5],
    pub score: f32,
}

/// One head: `(stride, cls, obj, bbox, kps)`.
pub type Head<'a> = (usize, &'a [f32], &'a [f32], &'a [f32], &'a [f32]);

/// Faces scoring at least `min_score` on a square `size`×`size` input.
pub fn yunet_decode(size: usize, heads: &[Head], min_score: f32) -> Vec<Detection> {
    let mut out = Vec::new();
    for &(stride, cls, obj, bbox, kps) in heads {
        let cols = size / stride;
        for (idx, (c, o)) in cls.iter().zip(obj).enumerate() {
            let score = (c.clamp(0.0, 1.0) * o.clamp(0.0, 1.0)).sqrt();
            if score < min_score || bbox.len() < idx * 4 + 4 || kps.len() < idx * 10 + 10 {
                continue;
            }
            let (col, row, s) = ((idx % cols) as f32, (idx / cols) as f32, stride as f32);
            let b = &bbox[idx * 4..idx * 4 + 4];
            let (w, h) = (b[2].exp() * s, b[3].exp() * s);
            let (cx, cy) = ((col + b[0]) * s, (row + b[1]) * s);
            let k = &kps[idx * 10..idx * 10 + 10];
            let landmarks = std::array::from_fn(|n| [(k[2 * n] + col) * s, (k[2 * n + 1] + row) * s]);
            out.push(Detection { rect: [cx - w / 2.0, cy - h / 2.0, w, h], landmarks, score });
        }
    }
    out
}

fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    let inter = w.max(0.0) * h.max(0.0);
    inter / (a[2] * a[3] + b[2] * b[3] - inter).max(f32::EPSILON)
}

/// Surest first, dropping any box that overlaps a kept one by more than `max_iou`.
pub fn nms(mut found: Vec<Detection>, max_iou: f32) -> Vec<Detection> {
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept: Vec<Detection> = Vec::new();
    for d in found {
        if kept.iter().all(|k| iou(&k.rect, &d.rect) <= max_iou) {
            kept.push(d);
        }
    }
    kept
}
