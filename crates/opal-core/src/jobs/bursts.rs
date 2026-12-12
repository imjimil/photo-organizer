//! Bursts: shots from one camera, a moment apart, that look alike. They stack behind one cover: the shot the
//! user picked, else the sharpest.
use std::collections::HashMap;

use image::DynamicImage;

use crate::embed::cosine;
use crate::error::Result;
use crate::library::{decode, is_video};
use crate::store::{Flag, Store};
use crate::types::{ContentHash, VecKind};

/// The setting that turns stacking off ("0"); on unless set.
pub const STACK_BURSTS: &str = "stack_bursts";
/// Seconds between one shot and the next (capture times are whole seconds).
const GAP_S: i64 = 2;
/// Image cosine at or above which consecutive shots are the same scene.
const LOOK_ALIKE: f32 = 0.92;
/// Edge the shots are read at to compare sharpness.
const SHARPNESS_EDGE: u32 = 512;

/// Finds the bursts again and replaces the kept ones; a Pick stays the cover. Returns how many there are.
pub fn refresh_bursts(store: &Store, image_model: &str) -> Result<usize> {
    if store.setting(STACK_BURSTS)?.as_deref() == Some("0") {
        store.put_bursts(&[])?;
        return Ok(0);
    }
    let cameras = store.cameras()?;
    let rows = store.burst_candidates()?;
    let mut vectors: HashMap<ContentHash, Option<Vec<f32>>> = HashMap::new();
    let mut vector = |h: &ContentHash| -> Result<Option<Vec<f32>>> {
        if let Some(v) = vectors.get(h) {
            return Ok(v.clone());
        }
        let v = store.vector(VecKind::Image, image_model, h)?;
        vectors.insert(h.clone(), v.clone());
        Ok(v)
    };
    // Per camera, its latest shot and the group that shot is in (other cameras' shots may come between).
    let mut last: HashMap<&str, (usize, usize)> = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let Some(camera) = cameras.get(&r.file.content_hash) else { continue };
        if is_video(&r.abs_path) {
            continue;
        }
        let joins = match last.get(camera.as_str()) {
            Some(&(j, _)) if r.taken_at.unwrap_or(0) - rows[j].taken_at.unwrap_or(0) <= GAP_S => {
                match (vector(&rows[j].file.content_hash)?, vector(&r.file.content_hash)?) {
                    (Some(a), Some(b)) => cosine(&a, &b) >= LOOK_ALIKE,
                    _ => false,
                }
            }
            _ => false,
        };
        let g = match (joins, last.get(camera.as_str())) {
            (true, Some(&(_, g))) => g,
            _ => {
                groups.push(Vec::new());
                groups.len() - 1
            }
        };
        groups[g].push(i);
        last.insert(camera, (i, g));
    }
    let bursts: Vec<(Vec<ContentHash>, usize)> = groups
        .into_iter()
        .filter(|g| g.len() >= 2)
        .map(|g| {
            let cover = g.iter().position(|&i| rows[i].flag == Flag::Pick).unwrap_or_else(|| sharpest(g.iter().map(|&i| &rows[i].abs_path)));
            (g.iter().map(|&i| rows[i].file.content_hash.clone()).collect(), cover)
        })
        .collect();
    store.put_bursts(&bursts)?;
    Ok(bursts.len())
}

/// The position of the sharpest picture; the first when none can be read.
fn sharpest<'a>(paths: impl Iterator<Item = &'a std::path::PathBuf>) -> usize {
    let scores: Vec<f64> = paths.map(|p| decode::open_max(p, SHARPNESS_EDGE).map_or(0.0, |im| sharpness(&im))).collect();
    scores.iter().enumerate().fold(0, |best, (i, &s)| if s > scores[best] { i } else { best })
}

/// Variance of the Laplacian of the picture's brightness: higher is sharper (more fine detail in focus).
pub fn sharpness(im: &DynamicImage) -> f64 {
    let g = im.to_luma8();
    let (w, h) = g.dimensions();
    if w < 3 || h < 3 {
        return 0.0;
    }
    let px = |x: u32, y: u32| f64::from(g.get_pixel(x, y)[0]);
    let (mut sum, mut sq, mut n) = (0.0, 0.0, 0.0);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let l = px(x - 1, y) + px(x + 1, y) + px(x, y - 1) + px(x, y + 1) - 4.0 * px(x, y);
            sum += l;
            sq += l * l;
            n += 1.0;
        }
    }
    sq / n - (sum / n).powi(2)
}
