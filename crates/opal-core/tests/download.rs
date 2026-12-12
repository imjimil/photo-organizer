use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::Mutex;

use opal_core::error::Result;
use opal_core::library::CancelToken;
use opal_core::models::download::{download, missing, Fetch, ModelFile};
use sha2::{Digest, Sha256};

/// Serves bytes by URL suffix and records the `from` offset of each request.
struct FakeFetch {
    files: HashMap<&'static str, Vec<u8>>,
    froms: Mutex<Vec<u64>>,
}

impl Fetch for FakeFetch {
    fn get(&self, url: &str, from: u64) -> Result<Box<dyn Read + Send>> {
        self.froms.lock().unwrap().push(from);
        let (_, bytes) = self.files.iter().find(|(k, _)| url.ends_with(*k)).expect("unknown url");
        Ok(Box::new(Cursor::new(bytes[from as usize..].to_vec())))
    }
}

fn sha(bytes: &[u8]) -> &'static str {
    Box::leak(Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>().into_boxed_str())
}

fn file(path: &'static str, bytes: &[u8]) -> ModelFile {
    ModelFile { repo: "org/model", rev: "abc", path, size: bytes.len() as u64, sha256: sha(bytes) }
}

fn fake(entries: &[(&'static str, Vec<u8>)]) -> FakeFetch {
    FakeFetch { files: entries.iter().cloned().collect(), froms: Mutex::new(vec![]) }
}

#[test]
fn downloads_and_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (vec![1u8; 1000], vec![2u8; 3000]);
    let files = [file("tokenizer.json", &a), file("onnx/model.onnx", &b)];
    let f = fake(&[("tokenizer.json", a.clone()), ("onnx/model.onnx", b.clone())]);
    let last = Mutex::new((0, 0));
    download(dir.path(), &files, &f, &CancelToken::new(), &|p| *last.lock().unwrap() = (p.done, p.total)).unwrap();
    assert_eq!(std::fs::read(dir.path().join("org/model/tokenizer.json")).unwrap(), a);
    assert_eq!(std::fs::read(dir.path().join("org/model/onnx/model.onnx")).unwrap(), b);
    assert!(!dir.path().join("org/model/onnx/model.onnx.part").exists());
    assert_eq!(*last.lock().unwrap(), (4000, 4000));
    assert!(missing(dir.path(), &files).is_empty());
}

#[test]
fn resume_and_verify() {
    let dir = tempfile::tempdir().unwrap();
    let bytes: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
    let files = [file("model.onnx_data", &bytes)];
    let part = dir.path().join("org/model/model.onnx_data.part");
    std::fs::create_dir_all(part.parent().unwrap()).unwrap();
    std::fs::write(&part, &bytes[..2500]).unwrap();
    let f = fake(&[("model.onnx_data", bytes.clone())]);
    download(dir.path(), &files, &f, &CancelToken::new(), &|_| {}).unwrap();
    assert_eq!(*f.froms.lock().unwrap(), vec![2500]);
    assert_eq!(std::fs::read(dir.path().join("org/model/model.onnx_data")).unwrap(), bytes);
}

#[test]
fn bad_checksum_is_removed() {
    let dir = tempfile::tempdir().unwrap();
    let files = [file("model.onnx", &[7u8; 100])];
    let f = fake(&[("model.onnx", vec![8u8; 100])]);
    let err = download(dir.path(), &files, &f, &CancelToken::new(), &|_| {}).unwrap_err().to_string();
    assert!(err.contains("checksum"), "{err}");
    assert!(!dir.path().join("org/model/model.onnx").exists());
    assert!(!dir.path().join("org/model/model.onnx.part").exists());
}

#[test]
fn missing_reports_only_absent_or_wrong_size() {
    let dir = tempfile::tempdir().unwrap();
    let files = [file("a", &[1u8; 10]), file("b", &[1u8; 10]), file("c", &[1u8; 10])];
    let root = dir.path().join("org/model");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a"), [1u8; 10]).unwrap();
    std::fs::write(root.join("b"), [1u8; 9]).unwrap();
    let paths: Vec<_> = missing(dir.path(), &files).iter().map(|f| f.path).collect();
    assert_eq!(paths, vec!["b", "c"]);
}

#[test]
fn cancel_keeps_partial_for_resume() {
    let dir = tempfile::tempdir().unwrap();
    let files = [file("x", &[3u8; 10])];
    let f = fake(&[("x", vec![3u8; 10])]);
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(download(dir.path(), &files, &f, &cancel, &|_| {}).is_err());
    assert!(!dir.path().join("org/model/x").exists());
}

#[test]
#[ignore = "network: fetches 570 KB from huggingface.co"]
fn real_download_small_file() {
    use opal_core::models::{download::HttpFetch, TIER1};
    let dir = tempfile::tempdir().unwrap();
    let small: Vec<ModelFile> = TIER1.iter().filter(|f| f.path == "onnx/model_quantized.onnx").cloned().collect();
    download(dir.path(), &small, &HttpFetch::default(), &CancelToken::new(), &|_| {}).unwrap();
    assert!(missing(dir.path(), &small).is_empty());
}

#[test]
#[ignore = "network: fetches 570 KB from huggingface.co in 100 KB ranges"]
fn real_download_in_small_chunks() {
    use opal_core::models::{download::HttpFetch, TIER1};
    let dir = tempfile::tempdir().unwrap();
    let small: Vec<ModelFile> = TIER1.iter().filter(|f| f.path == "onnx/model_quantized.onnx").cloned().collect();
    download(dir.path(), &small, &HttpFetch::with_chunk(100_000), &CancelToken::new(), &|_| {}).unwrap();
    assert!(missing(dir.path(), &small).is_empty());
}

#[test]
fn a_file_from_another_host_downloads_from_there_into_its_own_folder() {
    let f = ModelFile { repo: "ocrs", rev: "https://example.com/models", path: "a.onnx", size: 1, sha256: "" };
    assert_eq!(f.url(), "https://example.com/models/a.onnx");
    assert_eq!(f.dest(std::path::Path::new("/m")), std::path::Path::new("/m/ocrs/a.onnx"));
    let hf = ModelFile { repo: "org/model", rev: "abc", path: "x.onnx", size: 1, sha256: "" };
    assert_eq!(hf.url(), "https://huggingface.co/org/model/resolve/abc/x.onnx");
}
