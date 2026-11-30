#![allow(dead_code)]
use std::path::Path;

use opal_core::store::{ImageFile, Store};
use opal_core::types::{ContentHash, SourceId};

pub fn seed(store: &Store, source: &SourceId, rel: &str, bytes: &[u8]) -> ContentHash {
    let h = ContentHash::from_bytes(bytes);
    store
        .upsert_image(&ImageFile {
            source_id: source.clone(),
            rel_path: rel.into(),
            content_hash: h.clone(),
            size: bytes.len() as u64,
            mtime: 1_700_000_000,
            width: Some(10),
            height: Some(10),
        })
        .unwrap();
    h
}

pub fn store_with_source(dir: &Path) -> (Store, SourceId) {
    let store = Store::open_in_memory().unwrap();
    let id = store.add_source("lib", dir).unwrap();
    (store, id)
}
