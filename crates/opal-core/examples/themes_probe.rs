//! Calibrates Themes on real photos: prints every theme with its photos and writes a contact sheet per theme.
//! Usage:
//!   themes_probe db  <opal.db> <models dir> <models.toml> <cache dir>   (both readings, vectors from the library)
//!   themes_probe dir <folder>  <models dir> <models.toml> <cache dir>   (pictures only, embeds the folder)
//! Overrides for tuning: THEME_Z, THEME_LOOK_FLOOR, THEME_MEANING_FLOOR, THEME_TOPK, THEME_MIN. The cache dir keeps phrase and image
//! vectors (`vectors.json`) and gets `sheets/<n>-<title>.jpg`, the first 15 members of each theme.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use image::GenericImage;
use opal_core::models::{load_image_embedder, load_image_text_embedder, load_text_embedder, ModelConfig};
use opal_core::store::Store;
use opal_core::themes::{discover, Channel, Params, LOOK_FLOOR, MEANING_FLOOR, PARAMS, VOCABULARY};
use opal_core::types::VecKind;

fn env<T: std::str::FromStr>(k: &str, default: T) -> T {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

struct Cache {
    path: PathBuf,
    map: HashMap<String, Vec<f32>>,
}

impl Cache {
    fn open(dir: &Path) -> Cache {
        let path = dir.join("vectors.json");
        let map = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Cache { path, map }
    }
    /// Vectors for `keys`, computing the missing ones in one go with `make` (which loads its model once).
    fn get(&mut self, keys: &[String], make: impl FnOnce(&[String]) -> Vec<Vec<f32>>) -> Vec<Vec<f32>> {
        let mut todo: Vec<String> = keys.iter().filter(|k| !self.map.contains_key(*k)).cloned().collect();
        todo.dedup();
        if !todo.is_empty() {
            let t = std::time::Instant::now();
            for (k, v) in todo.iter().zip(make(&todo)) {
                self.map.insert(k.clone(), v);
            }
            std::fs::write(&self.path, serde_json::to_string(&self.map).unwrap()).unwrap();
            eprintln!("computed {} vectors in {:?}", todo.len(), t.elapsed());
        }
        keys.iter().map(|k| self.map[k].clone()).collect()
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mode, source, models, out) = (a[1].as_str(), Path::new(&a[2]), Path::new(&a[3]).to_path_buf(), Path::new(&a[5]));
    let cfg = ModelConfig::load(Path::new(&a[4])).unwrap();
    std::fs::create_dir_all(out).unwrap();
    let mut cache = Cache::open(out);
    let (image_model, text_model) = (cfg.image_model_id(), cfg.text_model_id());

    let looks: Vec<String> = VOCABULARY.iter().filter_map(|p| p.look).map(|l| format!("{image_model}|{l}")).collect();
    let look_vecs: HashMap<String, Vec<f32>> = looks.iter().cloned().zip(cache.get(&looks, |todo| {
        let m = load_image_text_embedder(&cfg, &models).unwrap();
        todo.iter().map(|k| m.embed_text(k.split_once('|').unwrap().1).unwrap()).collect()
    })).collect();
    let look_phrases: Vec<(usize, Vec<f32>)> = VOCABULARY.iter().enumerate().filter_map(|(i, p)| Some((i, look_vecs[&format!("{image_model}|{}", p.look?)].clone()))).collect();

    // `files[i]` is photo i; `pics` and `words` are its readings.
    let (mut files, mut pics, mut words) = (Vec::<PathBuf>::new(), Vec::new(), Vec::new());
    let mut meaning_phrases: Vec<(usize, Vec<f32>)> = vec![];
    if mode == "dir" {
        files = std::fs::read_dir(source).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jpg")).collect();
        files.sort();
        let keys: Vec<String> = files.iter().map(|f| format!("{image_model}|file:{}", f.display())).collect();
        let vecs = cache.get(&keys, |todo| {
            let m = load_image_embedder(&cfg, &models).unwrap();
            let paths: Vec<PathBuf> = todo.iter().map(|k| PathBuf::from(k.split_once("|file:").unwrap().1)).collect();
            paths.chunks(8).flat_map(|c| m.embed_images(&c.iter().map(|p| p.as_path()).collect::<Vec<_>>())).map(|r| r.unwrap()).collect()
        });
        pics = vecs.into_iter().enumerate().collect();
    } else {
        let store = Store::open(source).unwrap();
        let mut hashes: Vec<_> = store.visible_hashes().unwrap().into_iter().collect();
        hashes.sort_by(|a, b| a.0.cmp(&b.0));
        for h in &hashes {
            let i = files.len();
            files.push(store.images_for_hash(h).unwrap()[0].abs_path.clone());
            if let Some(v) = store.vector(VecKind::Image, &image_model, h).unwrap() {
                pics.push((i, v));
            }
            if let Some(v) = store.vector(VecKind::TextQuote, &text_model, h).unwrap() {
                words.push((i, v));
            }
        }
        let means: Vec<String> = VOCABULARY.iter().flat_map(|p| p.meaning.iter().chain(p.also)).map(|m| format!("{text_model}|{m}")).collect();
        let mean_vecs: HashMap<String, Vec<f32>> = means.iter().cloned().zip(cache.get(&means, |todo| {
            let m = load_text_embedder(&cfg, &models).unwrap();
            todo.iter().map(|k| m.embed_query(k.split_once('|').unwrap().1).unwrap()).collect()
        })).collect();
        meaning_phrases = VOCABULARY.iter().enumerate().flat_map(|(i, p)| p.meaning.iter().chain(p.also).map(move |m| (i, m))).map(|(i, m)| (i, mean_vecs[&format!("{text_model}|{m}")].clone())).collect();
    }

    let params = Params {
        z: env("THEME_Z", PARAMS.z),
        top_k: env("THEME_TOPK", PARAMS.top_k),
        min_theme: env("THEME_MIN", PARAMS.min_theme),
        ..PARAMS
    };
    let titles: Vec<&str> = VOCABULARY.iter().map(|p| p.title).collect();
    let t = std::time::Instant::now();
    let (look_floor, meaning_floor) = (env("THEME_LOOK_FLOOR", LOOK_FLOOR), env("THEME_MEANING_FLOOR", MEANING_FLOOR));
    let (mut look, mut meaning) = (Channel::new(look_phrases, look_floor), Channel::new(meaning_phrases, meaning_floor));
    look.add(&pics);
    meaning.add(&words);
    let channels = [look, meaning];
    let themes = discover(&channels, &titles, files.len(), &params);
    println!("{} photos ({} pictures, {} with words), {:?}, floors {look_floor}/{meaning_floor}: {} themes in {:?}\n", files.len(), pics.len(), words.len(), params, themes.len(), t.elapsed());

    let sheets = out.join("sheets");
    let _ = std::fs::remove_dir_all(&sheets);
    std::fs::create_dir_all(&sheets).unwrap();
    for (n, th) in themes.iter().enumerate() {
        println!("## {} ({} photos, score {:.1})", th.title, th.members.len(), th.score);
        for (i, z) in &th.members {
            println!("  z {z:5.2}  {}", files[*i].file_name().unwrap().to_string_lossy());
        }
        // 5 × 3 tiles of 200 px.
        let mut sheet = image::RgbImage::from_pixel(1000, 600, image::Rgb([255, 255, 255]));
        for (k, (i, _)) in th.members.iter().take(15).enumerate() {
            if let Ok(img) = image::open(&files[*i]) {
                let tile = img.resize_to_fill(196, 196, image::imageops::FilterType::Triangle).to_rgb8();
                let _ = sheet.copy_from(&tile, (k % 5) as u32 * 200 + 2, (k / 5) as u32 * 200 + 2);
            }
        }
        sheet.save(sheets.join(format!("{n:02}-{}.jpg", th.title.replace(' ', "_")))).unwrap();
    }
    let in_any: std::collections::HashSet<usize> = themes.iter().flat_map(|t| t.members.iter().map(|m| m.0)).collect();
    println!("\nphotos in at least one theme: {} of {}", in_any.len(), files.len());
}
