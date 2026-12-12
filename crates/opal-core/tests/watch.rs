mod common;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use common::write_png;
use opal_core::library::Watcher;

fn counter() -> (Arc<AtomicUsize>, Box<dyn Fn() + Send>) {
    let n = Arc::new(AtomicUsize::new(0));
    let m = n.clone();
    (n, Box::new(move || {
        m.fetch_add(1, Ordering::SeqCst);
    }))
}

/// FSEvents can deliver the watch's own setup a little late; give it a moment before writing.
fn settle() {
    std::thread::sleep(Duration::from_millis(300));
}

#[test]
fn burst_triggers_one_rescan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (n, cb) = counter();
    let _w = Watcher::start(vec![root.clone()], Duration::from_millis(500), cb).unwrap();
    settle();
    for i in 0..50u8 {
        write_png(&root.join(format!("shot{i}.png")), 4, 4, i);
    }
    std::thread::sleep(Duration::from_millis(2000));
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

#[test]
fn hidden_and_non_images_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (n, cb) = counter();
    let _w = Watcher::start(vec![root.clone()], Duration::from_millis(300), cb).unwrap();
    settle();
    std::fs::write(root.join(".DS_Store"), b"x").unwrap();
    std::fs::write(root.join("notes.txt"), b"x").unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(n.load(Ordering::SeqCst), 0);
}

#[test]
fn missing_root_does_not_fail_watch() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (n, cb) = counter();
    let w = Watcher::start(vec![root.join("unplugged-drive"), root.clone()], Duration::from_millis(300), cb);
    assert!(w.is_ok());
    settle();
    write_png(&root.join("a.png"), 4, 4, 1);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

#[test]
fn change_pending_when_watcher_stops_is_not_lost() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (n, cb) = counter();
    let w = Watcher::start(vec![root.clone()], Duration::from_secs(2), cb).unwrap();
    settle();
    write_png(&root.join("late.png"), 4, 4, 1);
    std::thread::sleep(Duration::from_millis(400)); // event arrived, still inside the debounce window
    drop(w);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(n.load(Ordering::SeqCst), 1);
}

#[test]
fn sidecar_writes_do_not_trigger() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (n, cb) = counter();
    let _w = Watcher::start(vec![root.clone()], Duration::from_millis(300), cb).unwrap();
    settle();
    for side in ["a.png.xmp", "a.xmp"] {
        std::fs::write(root.join(format!("{side}.opal-part")), b"<x/>").unwrap();
        std::fs::rename(root.join(format!("{side}.opal-part")), root.join(side)).unwrap();
    }
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(n.load(Ordering::SeqCst), 0);
}
