//! Library backups: daily copies of the database, kept for a while, and restored when asked or when the live
//! file is damaged.
mod common;
use std::path::Path;

use opal_core::store::backup::{self, backup_due, check, list, restore, rotate};
use opal_core::store::Store;

fn day(y: i32, m: u32, d: u32) -> i64 {
    use chrono::TimeZone;
    chrono::Local.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap().timestamp()
}

fn library(path: &Path) -> Store {
    let s = Store::open(path).unwrap();
    let src = s.add_source("lib", Path::new("/lib")).unwrap();
    let a = common::seed(&s, &src, "a.png", b"a");
    common::seed(&s, &src, "b.png", b"b");
    common::seed(&s, &src, "c.png", b"c");
    s.set_rating(std::slice::from_ref(&a), 4).unwrap();
    let album = s.create_album("Trip").unwrap();
    s.add_to_album(album, &[a]).unwrap();
    s
}

#[test]
fn backup_is_a_working_copy() {
    let dir = tempfile::tempdir().unwrap();
    let s = library(&dir.path().join("opal.db"));
    let dest = dir.path().join("backups/opal-2026-12-11.db");
    s.backup_to(&dest).unwrap();
    assert!(!dir.path().join("backups/opal-2026-12-11.db.part").exists());
    let copy = Store::open(&dest).unwrap();
    assert_eq!(copy.recent_images(10).unwrap().iter().filter(|r| r.rating == 4).count(), 1);
    let info = list(&dir.path().join("backups")).unwrap();
    assert_eq!((info.len(), info[0].items, info[0].albums), (1, 3, 1));
}

#[test]
fn rotate_keeps_7_daily_4_weekly() {
    let dir = tempfile::tempdir().unwrap();
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
    for i in 0..60 {
        let d = today - chrono::Duration::days(i);
        std::fs::write(dir.path().join(format!("opal-{d}.db")), b"x").unwrap();
    }
    std::fs::write(dir.path().join("opal-before-restore.db"), b"x").unwrap();
    rotate(dir.path(), day(2026, 12, 11)).unwrap();
    let mut left: Vec<String> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    let want = [
        "opal-2026-11-15.db", "opal-2026-11-22.db", "opal-2026-11-29.db", "opal-2026-12-04.db", // the newest of each of 4 weeks
        "opal-2026-12-05.db", "opal-2026-12-06.db", "opal-2026-12-07.db", "opal-2026-12-08.db", "opal-2026-12-09.db", "opal-2026-12-10.db", "opal-2026-12-11.db",
        "opal-before-restore.db", // not a dated backup: left alone
    ];
    assert_eq!(left, want);
}

#[test]
fn check_rejects_garbage() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.db");
    std::fs::write(&bad, (0..8192).map(|i| (i * 31 % 251) as u8).collect::<Vec<_>>()).unwrap();
    assert!(check(&bad).is_err());
    assert!(check(&dir.path().join("missing.db")).is_err());
    library(&dir.path().join("good.db"));
    check(&dir.path().join("good.db")).unwrap();
}

#[test]
fn backup_due_once_a_day() {
    let dir = tempfile::tempdir().unwrap();
    assert!(backup_due(dir.path(), day(2026, 12, 11)));
    std::fs::write(dir.path().join("opal-2026-12-10.db"), b"x").unwrap();
    assert!(backup_due(dir.path(), day(2026, 12, 11)), "only yesterday's");
    std::fs::write(dir.path().join(backup::name_for(day(2026, 12, 11))), b"x").unwrap();
    assert!(!backup_due(dir.path(), day(2026, 12, 11)));
}

#[test]
fn restore_keeps_the_library_it_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("opal.db");
    let s = library(&live);
    let saved = dir.path().join("backups/opal-2026-12-10.db");
    s.backup_to(&saved).unwrap();
    s.create_album("Made after the backup").unwrap();
    drop(s);
    restore(&saved, &live).unwrap();
    let names = |p: &Path| Store::open(p).unwrap().albums().unwrap().into_iter().map(|a| a.name).collect::<Vec<_>>();
    assert_eq!(names(&live), vec!["Trip"]);
    let before = dir.path().join("opal-before-restore.db");
    assert_eq!(names(&before).len(), 2, "the replaced library is kept");
}

#[test]
fn restore_refuses_a_damaged_backup() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("opal.db");
    drop(library(&live));
    let bad = dir.path().join("opal-2026-12-10.db");
    std::fs::write(&bad, b"not a database at all, not even close........").unwrap();
    assert!(restore(&bad, &live).is_err());
    assert_eq!(Store::open(&live).unwrap().albums().unwrap().len(), 1, "the live library is untouched");
}

#[cfg(unix)]
#[test]
fn a_restore_that_fails_midway_puts_the_library_back() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("opal.db");
    let back = dir.path().join("backups/opal-2026-12-01.db");
    library(&live).backup_to(&back).unwrap();
    std::fs::write(dir.path().join("opal.db-wal"), b"wal").unwrap();
    // The old journal can't be put aside: a folder (with something in it) has its name.
    std::fs::create_dir_all(dir.path().join("opal-before-restore.db-wal/x")).unwrap();
    let before = std::fs::read(&live).unwrap();
    assert!(restore(&back, &live).is_err());
    assert_eq!(std::fs::read(&live).unwrap(), before, "the library is as it was");
    assert_eq!(std::fs::read(dir.path().join("opal.db-wal")).unwrap(), b"wal");
}

#[test]
fn a_restore_cut_off_midway_is_undone_at_launch() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("opal.db");
    library(&live);
    // The app stopped after the library was put aside and before the backup took its place.
    std::fs::rename(&live, dir.path().join("opal-before-restore.db")).unwrap();
    backup::recover_interrupted(&live).unwrap();
    check(&live).expect("the library is back");
    backup::recover_interrupted(&live).unwrap(); // nothing to do: no harm
    assert!(live.exists());
}
