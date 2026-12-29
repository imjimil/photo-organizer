//! Indexes a library with Tier 1 and scores search quality against `eval/`.
//! Usage: opal-eval --library DIR --db FILE --models-dir DIR [--eval-dir eval] [--config FILE] [--baseline FILE] [--update-baseline]
//! `--config` scores another model set (default `<eval-dir>/models.toml`).
//! `--pool FILE` writes each query's top 10 for grading (JSON lines) instead of scoring.

use std::path::PathBuf;
use std::process::ExitCode;

use opal_core::eval::{load_labels, load_queries, regressed, run_eval, EvalQuery, EvalReport};
use opal_core::jobs::{Gate, Tier1};
use opal_core::library::{scan_source, CancelToken};
use opal_core::models::{load_image_embedder, load_image_text_embedder, load_text_embedder, ModelConfig};
use opal_core::ocr::native_ocr;
use opal_core::search::{parse, SearchEngine, Tuning};
use opal_core::store::Store;

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

/// Precision and recall of Pets (and of dog vs cat) at a range of margins, against `{rel_path, dog, cat}` lines.
fn pets_report(store: &Store, look: &dyn opal_core::embed::ImageTextEmbedder, truth: &std::path::Path) -> opal_core::error::Result<()> {
    use opal_core::pets::{classify, Pet, PROMPTS};
    use opal_core::types::VecKind;
    #[derive(serde::Deserialize)]
    struct T {
        rel_path: String,
        dog: bool,
        cat: bool,
    }
    let want: std::collections::HashMap<String, (bool, bool)> = std::fs::read_to_string(truth)?.lines().filter_map(|l| serde_json::from_str::<T>(l).ok()).map(|t| (t.rel_path, (t.dog, t.cat))).collect();
    let prompts: Vec<Vec<f32>> = PROMPTS.iter().map(|(p, _)| look.embed_text(p)).collect::<opal_core::error::Result<_>>()?;
    let mut photos = Vec::new();
    let mut after = 0;
    loop {
        let page = store.vectors_after(VecKind::Image, look.model_id(), after, 500)?;
        let Some(last) = page.last() else { break };
        after = last.0;
        for (_, h, v) in page {
            for r in store.images_for_hash(&h)? {
                if let Some(&t) = want.get(&r.file.rel_path) {
                    photos.push((v.clone(), t));
                }
            }
        }
    }
    let pets = photos.iter().filter(|(_, (d, c))| *d || *c).count();
    println!("pets: {} photos, {pets} with a dog or a cat", photos.len());
    println!("{:>7} {:>9} {:>7} {:>11}", "margin", "precision", "recall", "kind right");
    for m in [-0.02f32, -0.01, 0.0, 0.005, 0.01, 0.015, 0.02, 0.03, 0.04] {
        let (mut tp, mut fp, mut right) = (0, 0, 0);
        for (v, (d, c)) in &photos {
            if let Some(p) = classify(v, &prompts, m) {
                if *d || *c {
                    tp += 1;
                    right += usize::from((p == Pet::Dog && *d) || (p == Pet::Cat && *c));
                } else {
                    fp += 1;
                }
            }
        }
        println!("{m:>7.3} {:>9.3} {:>7.3} {:>11.3}", tp as f64 / (tp + fp).max(1) as f64, tp as f64 / pets.max(1) as f64, right as f64 / tp.max(1) as f64);
    }
    Ok(())
}

/// Each query's ten best different photos, as `{query_id, text, rel_path}` lines.
fn pool(engine: &SearchEngine, queries: &[EvalQuery], out: &std::path::Path) -> opal_core::error::Result<ExitCode> {
    let mut lines = String::new();
    for q in queries {
        let mut seen = std::collections::HashSet::new();
        let hits = engine.search(&parse(&q.text), 50)?;
        for h in hits.into_iter().filter(|h| seen.insert(h.content_hash.clone())).take(10) {
            lines += &format!("{}\n", serde_json::json!({ "query_id": q.id, "text": q.text, "rel_path": h.rel_path }));
        }
    }
    std::fs::write(out, lines)?;
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> opal_core::error::Result<ExitCode> {
    let need = |n: &str| arg(n).map(PathBuf::from).ok_or_else(|| opal_core::error::Error::InvalidInput(format!("missing {n}")));
    let (library, db, models_dir) = (need("--library")?, need("--db")?, need("--models-dir")?);
    let eval_dir = arg("--eval-dir").map_or_else(|| PathBuf::from("eval"), PathBuf::from);
    let baseline = arg("--baseline").map_or_else(|| eval_dir.join("baseline.json"), PathBuf::from);

    let cfg = ModelConfig::load(&arg("--config").map_or_else(|| eval_dir.join("models.toml"), PathBuf::from))?;
    let (text, image, ocr) = (load_text_embedder(&cfg, &models_dir)?, load_image_embedder(&cfg, &models_dir)?, native_ocr(&models_dir)?);
    let store = Store::open(&db)?;
    store.add_source("eval", &library)?;
    let src = store.list_sources()?.into_iter().find(|s| s.path == library).expect("source just added");
    let cancel = CancelToken::new();
    let scan = scan_source(&store, &src, &db.with_extension("thumbs"), &cancel)?;
    eprintln!("scan: {scan:?}");
    let stats = Tier1 { store: &store, ocr: ocr.as_ref(), text: text.as_ref(), image: image.as_ref(), faces: None, gate: &|| Gate::Go }.run(&cancel, &|p| {
        if p.done == p.total {
            eprintln!("{:?}: {}/{} ({} failed) {:.1} img/s", p.stage, p.done, p.total, p.failed, p.images_per_sec);
        }
    })?;
    eprintln!("tier1: {stats:?}");
    drop(image); // the app frees the image tower after indexing; search needs only the text towers
    let image_text = load_image_text_embedder(&cfg, &models_dir)?;

    if let Some(truth) = arg("--pets") {
        pets_report(&store, image_text.as_ref(), &PathBuf::from(truth))?;
    }
    let tuning = Tuning::load(&store, text.as_ref(), image_text.as_ref(), cfg.ranking)?;
    let engine = SearchEngine { store: &store, text: text.as_ref(), image_text: image_text.as_ref(), tuning: &tuning };
    if let Some(out) = arg("--pool") {
        return pool(&engine, &load_queries(&eval_dir)?, &PathBuf::from(out));
    }
    let report = run_eval(&engine, &load_queries(&eval_dir)?, &load_labels(&eval_dir)?)?;
    println!("{:<5} {:<8} {:>7} {:>8} {:>6} {:>7} {:>6} {:>6} {:>6}", "id", "kind", "nDCG10", "Rec20", "MRR", "ms", "shown", "right", "of");
    for q in &report.per_query {
        println!("{:<5} {:<8} {:>7.3} {:>8.3} {:>6.3} {:>7.1} {:>6} {:>6} {:>6}", q.id, q.kind, q.ndcg10, q.recall20, q.mrr, q.ms, q.shown, q.shown_right, q.right);
    }
    println!("mean nDCG@10 {:.3}  Recall@20 {:.3}  MRR {:.3}  p95 {:.0} ms", report.mean_ndcg10, report.mean_recall20, report.mean_mrr, report.p95_ms);
    println!("shown: {:.2} of them right, {:.2} of the right ones", report.shown_precision, report.shown_recall);

    if flag("--update-baseline") {
        std::fs::write(&baseline, serde_json::to_string_pretty(&report).expect("report serializes"))?;
        println!("baseline written to {}", baseline.display());
        return Ok(ExitCode::SUCCESS);
    }
    if let Ok(text) = std::fs::read_to_string(&baseline) {
        let base: EvalReport = serde_json::from_str(&text).map_err(|e| opal_core::error::Error::InvalidInput(e.to_string()))?;
        if regressed(report.mean_ndcg10, base.mean_ndcg10) {
            println!("REGRESSION: nDCG@10 {:.3} < baseline {:.3}", report.mean_ndcg10, base.mean_ndcg10);
            return Ok(ExitCode::from(1));
        }
    }
    Ok(ExitCode::SUCCESS)
}
