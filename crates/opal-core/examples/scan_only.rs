//! Scan a folder into a database without loading models (thumbnails + metadata only).
//! `cargo run --release --example scan_only -- <folder> <db> <thumbs_dir>`
use std::path::Path;

use opal_core::library::{scan_source, CancelToken};
use opal_core::store::Store;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let store = Store::open(Path::new(&a[2])).unwrap();
    if store.list_sources().unwrap().is_empty() {
        store.add_source("demo_photos", Path::new(&a[1])).unwrap();
    }
    let src = store.list_sources().unwrap().remove(0);
    println!("{:?}", scan_source(&store, &src, Path::new(&a[3]), &CancelToken::new()).unwrap());
}
