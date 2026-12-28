//! What Opal finds in a folder of sample photos, as JSON for the website's live demo (docs/website.md):
//! `cargo run --release --example site_demo -- <folder> <plan.json> <queries.txt> <models dir> <work dir>`.
//! The plan gives each file its name, date and place (`[{file, name, taken, lat, lon, favorite}]`).
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use opal_core::faces::FaceNets;
use opal_core::jobs::{refresh_themes, themes_basis, FacePass, Gate, Tier1};
use opal_core::library::meta::{Facts, Meta, TakenFrom};
use opal_core::library::{scan_source, thumbnail_path, CancelToken};
use opal_core::models::{load_image_embedder, load_image_text_embedder, load_text_embedder, ModelConfig, FACES};
use opal_core::search::{filter_only, parse_knowing, similar, SearchEngine, SearchMode, Tuning};
use opal_core::store::{Sort, Store, View};
use serde_json::{json, Value};

fn main() {
    let args: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [folder, plan, queries, models, work] = &args[..] else { panic!("usage: site_demo <folder> <plan.json> <queries.txt> <models dir> <work dir>") };
    std::fs::create_dir_all(work).unwrap();
    let store = Store::open(&work.join("opal.db")).unwrap();
    let _ = store.add_source("Pictures", folder);
    let src = store.list_sources().unwrap().remove(0);
    let (thumbs, crops, stop) = (work.join("thumbs"), work.join("faces"), CancelToken::new());
    println!("{:?}", scan_source(&store, &src, &thumbs, &stop).unwrap());

    let plan: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
    let plan: HashMap<&str, &Value> = plan.iter().map(|p| (p["file"].as_str().unwrap(), p)).collect();
    let rows = store.page_sorted(&View::All, Sort::Newest, 0, 10_000).unwrap();
    for r in &rows {
        let p = plan[r.file.rel_path.as_str()];
        let facts = Facts { lat: p["lat"].as_f64(), lon: p["lon"].as_f64(), orientation: 1, ..Default::default() };
        store.set_meta(&src.id, &r.file.rel_path, &r.file.content_hash, &Meta { taken_at: p["taken"].as_i64(), taken_from: Some(TakenFrom::Exif), facts, ..Default::default() }).unwrap();
    }

    let cfg = ModelConfig::load(std::path::Path::new("eval/models.toml")).unwrap();
    let text = load_text_embedder(&cfg, models).unwrap();
    let ocr = opal_core::ocr::native_ocr(models).unwrap();
    {
        let image = load_image_embedder(&cfg, models).unwrap();
        let nets = FaceNets::load(&FACES[0].dest(models), &FACES[1].dest(models)).unwrap();
        let faces = Some(FacePass { finder: &nets, crops: &crops });
        println!("{:?}", Tier1 { store: &store, ocr: ocr.as_ref(), text: text.as_ref(), image: image.as_ref(), faces, gate: &|| Gate::Go }.run(&stop, &|_| {}).unwrap());
    }
    let look = load_image_text_embedder(&cfg, models).unwrap();
    println!("{} themes", refresh_themes(&store, look.as_ref(), text.as_ref()).unwrap());

    let tuning = Tuning::load(&store, text.as_ref(), look.as_ref(), cfg.ranking).unwrap();
    let engine = SearchEngine { store: &store, text: text.as_ref(), image_text: look.as_ref(), tuning: &tuning };
    let search = |q: &str| {
        let plan = parse_knowing(q, &store.person_names().unwrap());
        let hits = if plan.mode == SearchMode::FilterOnly { filter_only(&store, &plan, 200).unwrap() } else { engine.search(&plan, 200).unwrap() };
        let mut seen = HashSet::new();
        let hits: Vec<Value> = hits
            .into_iter()
            .filter(|h| seen.insert(h.content_hash.clone()))
            .take(80)
            .map(|h| {
                let k = &h.kinds;
                let why: Vec<&str> = [(k.exact || k.fts, "words"), (k.text_vec, "meaning"), (k.image_vec, "look"), (k.mood, "mood")].into_iter().filter_map(|(on, l)| on.then_some(l)).collect();
                json!([h.image_id.0, h.strong, why])
            })
            .collect();
        let exact: Vec<&String> = plan.exact_phrases.iter().chain(&plan.include_words).collect();
        json!({ "hits": hits, "exact": exact, "understood": plan.understood })
    };
    let found: serde_json::Map<String, Value> = std::fs::read_to_string(queries).unwrap().lines().map(str::trim).filter(|q| !q.is_empty()).map(|q| (q.to_string(), search(q))).collect();

    let rows = store.page_sorted(&View::All, Sort::Newest, 0, 10_000).unwrap();
    let photos: Vec<Value> = rows
        .iter()
        .map(|r| {
            let h = &r.file.content_hash;
            let near: Vec<i64> = similar(&store, &cfg.text_model_id(), &cfg.image_model_id(), h, 12).unwrap().into_iter().filter_map(|(h, _)| store.images_for_hash(&h).unwrap().first().map(|r| r.id.0)).collect();
            let place = store.facts(h).unwrap().and_then(|f| Some((f.lat?, f.lon?)));
            let city = place.and_then(|(lat, lon)| opal_core::geo::nearest(lat, lon));
            json!({ "id": r.id.0, "city": city.map(|c| format!("{}, {}", c.city, c.cc)), "file": r.file.rel_path, "size": r.file.size, "width": r.file.width, "height": r.file.height, "taken": r.taken_at, "burst": r.burst,
                "thumb": thumbnail_path(&thumbs, h), "text": store.ocr_text(h).unwrap().unwrap_or_default(), "at": place, "similar": near,
                "lines": opal_core::ocr::lines_for(&store, ocr.as_ref(), h, &r.abs_path).unwrap() })
        })
        .collect();
    let ids = |v: Vec<opal_core::types::ImageId>| v.into_iter().map(|i| i.0).collect::<Vec<_>>();
    let basis = themes_basis(&cfg.image_model_id(), &cfg.text_model_id());
    let out = json!({
        "photos": photos,
        "months": store.months(&View::All).unwrap(),
        "chapters": store.chapters(&View::All, 7).unwrap().into_iter().map(|c| json!({ "month": c.month, "count": c.count, "place": c.place, "covers": ids(c.covers.into_iter().map(|r| r.id).collect()) })).collect::<Vec<_>>(),
        "memories": opal_core::memories::memories(&store).unwrap(),
        "themes": store.themes(&basis).unwrap().into_iter().map(|t| json!({ "title": t.title, "cover": t.cover.0, "ids": ids(store.theme_images(&basis, &t.title).unwrap()) })).collect::<Vec<_>>(),
        "people": store.people().unwrap().into_iter().map(|p| json!({ "id": p.id, "face": crops.join(format!("{}.jpg", p.cover)), "ids": ids(store.person_images(p.id).unwrap()) })).collect::<Vec<_>>(),
        "places": opal_core::geo::places(&store).unwrap().into_iter().flat_map(|c| { let (country, cc) = (c.country.clone(), c.cc.clone()); c.cities.into_iter().map(move |x| json!({ "city": x.city, "country": country, "cc": cc, "count": x.count, "lat": x.lat, "lon": x.lon, "cover": x.cover })) }).collect::<Vec<_>>(),
        "kinds": opal_core::search::kind_counts(&store).unwrap(),
        "searches": found,
    });
    std::fs::write(work.join("demo.json"), serde_json::to_string(&out).unwrap()).unwrap();
}
