mod common;
use common::{seed, store_with_source};
use opal_core::store::{FtsQuery, Store};
use opal_core::types::{Stage, VecKind};

fn words(w: &[&str]) -> FtsQuery {
    FtsQuery { words: w.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

#[test]
fn open_twice_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opal.db");
    let v1 = Store::open(&path).unwrap().schema_version().unwrap();
    let v2 = Store::open(&path).unwrap().schema_version().unwrap();
    assert!(v1 >= 1);
    assert_eq!(v1, v2);
}

#[test]
fn fts_finds_phrase_and_partial_word() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h1 = seed(&s, &src, "a.png", b"a");
    s.put_ocr(&h1, "vision", "The sun will rise again").unwrap();
    let phrase = FtsQuery { phrases: vec!["sun will rise".into()], ..Default::default() };
    assert_eq!(s.fts(&phrase, 10).unwrap()[0].0, h1);
    assert!(s.fts(&words(&["risi"]), 10).unwrap().is_empty());
    assert_eq!(s.fts(&words(&["rise"]), 10).unwrap()[0].0, h1);
}

#[test]
fn fts_handles_unicode() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h1 = seed(&s, &src, "a.png", b"a");
    s.put_ocr(&h1, "vision", "Ne me quitte pas 💔 — 心").unwrap();
    assert_eq!(s.fts(&words(&["quitte"]), 10).unwrap()[0].0, h1);
    s.fts(&words(&["💔"]), 10).unwrap();
    s.fts(&words(&["心"]), 10).unwrap();
}

#[test]
fn knn_orders_by_cosine() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let hs: Vec<_> = ["a", "b", "c"].iter().map(|n| seed(&s, &src, n, n.as_bytes())).collect();
    s.ensure_vec_table(VecKind::Image, "m", 3).unwrap();
    for (h, v) in hs.iter().zip([[1.0, 0.0, 0.0], [0.9, 0.1, 0.0], [0.0, 1.0, 0.0]]) {
        s.put_vector(VecKind::Image, "m", h, &v).unwrap();
    }
    let got: Vec<_> = s.knn(VecKind::Image, "m", &[1.0, 0.0, 0.0], 3).unwrap().into_iter().map(|x| x.0).collect();
    assert_eq!(got, hs);
}

#[test]
fn failed_stage_is_not_pending_and_is_listed() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    assert_eq!(s.pending(Stage::Ocr, "fake", 10).unwrap().len(), 1);
    s.mark_failed(Stage::Ocr, &h, "decode error").unwrap();
    assert!(s.pending(Stage::Ocr, "fake", 10).unwrap().is_empty());
    let f = s.failures().unwrap();
    assert_eq!((f[0].content_hash.clone(), f[0].stage, f[0].reason.as_str()), (h, Stage::Ocr, "decode error"));
}

#[test]
fn pending_path_of_a_copy_in_two_folders_is_one_real_file() {
    // Folder and file name must come from the same row: /a/z/x.png and /b/a.png hold the same content.
    let (s, a) = store_with_source(std::path::Path::new("/a"));
    let b = s.add_source("b", std::path::Path::new("/b")).unwrap();
    seed(&s, &a, "z/x.png", b"same");
    seed(&s, &b, "a.png", b"same");
    let w = s.pending(Stage::Ocr, "fake", 10).unwrap();
    assert_eq!(w.len(), 1);
    assert!(
        [std::path::Path::new("/a/z/x.png"), std::path::Path::new("/b/a.png")].contains(&w[0].abs_path.as_path()),
        "{} is not a file in either folder",
        w[0].abs_path.display()
    );
}

#[test]
fn offline_source_hidden_not_deleted() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    s.set_source_online(&src, false).unwrap();
    assert!(!s.visible_hashes().unwrap().contains(&h));
    assert_eq!(s.images_for_hash(&h).unwrap().len(), 0);
    s.set_source_online(&src, true).unwrap();
    assert!(s.visible_hashes().unwrap().contains(&h));
}

#[test]
fn fts_phrase_matches_across_line_breaks() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    s.put_ocr(&h, "vision", "the grief stays\nand  we grow").unwrap();
    for p in ["the grief stays and we grow", "stays  and\twe"] {
        let q = FtsQuery { phrases: vec![p.into()], ..Default::default() };
        assert_eq!(s.fts(&q, 10).unwrap().len(), 1, "{p}");
    }
    let short = FtsQuery { phrases: vec!["stays\nand".into()], words: vec!["we".into()], ..Default::default() };
    assert_eq!(s.fts(&short, 10).unwrap().len(), 1, "LIKE fallback");
    assert_eq!(s.ocr_text(&h).unwrap().unwrap(), "the grief stays\nand  we grow", "display text keeps line breaks");
}

#[test]
fn library_page_shows_each_content_once_newest_first() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    seed(&s, &src, "copy/a.png", b"a");
    seed(&s, &src, "b.png", b"b");
    let page = s.page_sorted(&opal_core::store::View::All, opal_core::store::Sort::Newest, 0, 10).unwrap();
    assert_eq!(page.len(), 2);
    assert_eq!(s.page_sorted(&opal_core::store::View::All, opal_core::store::Sort::Newest, 1, 10).unwrap().len(), 1);
    let first = s.image(page.iter().find(|r| r.file.content_hash == a).unwrap().id.clone()).unwrap().unwrap();
    assert_eq!(first.file.content_hash, a);
}

#[test]
fn stats_count_visible_content_and_stages() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    seed(&s, &src, "copy/a.png", b"a");
    let b = seed(&s, &src, "b.png", b"b");
    s.mark_done(Stage::Ocr, &a, "x").unwrap();
    s.mark_failed(Stage::Ocr, &b, "bad").unwrap();
    let st = s.stats("txt", "img").unwrap();
    assert_eq!((st.images, st.ocr_done, st.text_done, st.image_done, st.failed), (2, 1, 0, 0, 1));
}

#[test]
fn remove_source_deletes_its_images() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    seed(&s, &src, "a.png", b"a");
    s.remove_source(&src).unwrap();
    assert!(s.list_sources().unwrap().is_empty());
    assert_eq!(s.stats("txt", "img").unwrap().images, 0);
}

#[test]
fn settings_roundtrip() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(store.setting("index_on_battery").unwrap(), None);
    store.set_setting("index_on_battery", "1").unwrap();
    store.set_setting("index_on_battery", "0").unwrap();
    assert_eq!(store.setting("index_on_battery").unwrap().as_deref(), Some("0"));
}

#[test]
fn failures_include_visible_files() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    seed(&s, &src, "copy/a.png", b"a");
    s.mark_failed(Stage::ImageEmbed, &h, "bad pixels").unwrap();
    let f = s.failures().unwrap();
    assert_eq!(f.len(), 1);
    let mut files: Vec<_> = f[0].files.iter().map(|r| r.file.rel_path.clone()).collect();
    files.sort();
    assert_eq!(files, vec!["a.png", "copy/a.png"]);
}

#[test]
fn retry_one_hash_only() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    let b = seed(&s, &src, "b.png", b"b");
    s.mark_failed(Stage::Ocr, &a, "x").unwrap();
    s.mark_failed(Stage::Ocr, &b, "y").unwrap();
    s.retry_failed_hash(&a).unwrap();
    let left: Vec<_> = s.failures().unwrap().into_iter().map(|f| f.content_hash).collect();
    assert_eq!(left, vec![b]);
    assert_eq!(s.pending(Stage::Ocr, "fake", 10).unwrap().len(), 1);
}

#[test]
fn has_pending_reports_any_stage_with_work() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    let stages = [(Stage::Ocr, "ocr"), (Stage::ImageEmbed, "img")];
    assert!(s.has_pending(&stages).unwrap());
    s.mark_done(Stage::Ocr, &h, "ocr").unwrap();
    assert!(s.has_pending(&stages).unwrap());
    s.mark_done(Stage::ImageEmbed, &h, "img").unwrap();
    assert!(!s.has_pending(&stages).unwrap());
}

#[test]
fn add_source_rejects_nested_and_aliased_folders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (pics, quotes, other) = (root.join("Pictures"), root.join("Pictures/Quotes"), root.join("Other"));
    for d in [&quotes, &other] {
        std::fs::create_dir_all(d).unwrap();
    }
    let s = Store::open_in_memory().unwrap();
    let id = s.add_source("Pictures", &pics).unwrap();
    assert_eq!(s.add_source("Pictures", &pics).unwrap(), id, "same folder again is the same source");
    assert!(s.add_source("Quotes", &quotes).is_err(), "inside an existing source");
    assert!(s.add_source("Root", &root).is_err(), "contains an existing source");
    #[cfg(unix)]
    {
        let link = root.join("link-to-pictures");
        std::os::unix::fs::symlink(&pics, &link).unwrap();
        assert!(s.add_source("Link", &link).is_err(), "same folder through a symlink");
    }
    assert!(s.add_source("Other", &other).is_ok());
}

#[test]
fn changed_ocr_text_invalidates_its_meaning_vector() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    s.ensure_vec_table(VecKind::TextQuote, "txt", 2).unwrap();
    s.put_ocr(&h, "fast", "keep goign").unwrap();
    s.mark_done(Stage::Ocr, &h, "fast").unwrap();
    s.put_vector(VecKind::TextQuote, "txt", &h, &[1.0, 0.0]).unwrap();
    s.mark_done(Stage::TextEmbed, &h, "txt").unwrap();
    s.put_ocr(&h, "accurate", "keep goign").unwrap(); // same words: nothing to redo
    assert!(s.pending(Stage::TextEmbed, "txt", 10).unwrap().is_empty());
    s.put_ocr(&h, "accurate", "keep going").unwrap();
    assert_eq!(s.pending(Stage::TextEmbed, "txt", 10).unwrap().len(), 1);
    assert_eq!(s.vector(VecKind::TextQuote, "txt", &h).unwrap(), None);
}

#[test]
fn has_pending_can_ignore_fallback_results() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    s.mark_done(Stage::Ocr, &h, "vision-fast").unwrap();
    assert!(s.has_pending(&[(Stage::Ocr, "vision")]).unwrap());
    assert!(s.pending_except(Stage::Ocr, "vision", "vision-fast", 10).unwrap().is_empty());
}

#[test]
fn text_lines_are_kept_until_the_words_change() {
    use opal_core::ocr::TextLine;
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    assert_eq!(s.ocr_lines(&h).unwrap(), None, "never read");
    s.put_ocr(&h, "vision", "keep going").unwrap();
    assert_eq!(s.ocr_lines(&h).unwrap(), None, "read before lines were stored: unknown, not empty");
    let line = TextLine { text: "keep going".into(), x: 0.1, y: 0.2, w: 0.5, h: 0.1 };
    s.put_ocr_lines(&h, std::slice::from_ref(&line)).unwrap();
    assert_eq!(s.ocr_lines(&h).unwrap(), Some(vec![line]));
    s.put_ocr(&h, "vision", "keep going").unwrap(); // same words again: boxes still valid
    assert!(s.ocr_lines(&h).unwrap().is_some());
    s.put_ocr(&h, "vision", "stop").unwrap();
    assert_eq!(s.ocr_lines(&h).unwrap(), None, "new words: old boxes dropped");
}

#[test]
fn ratings_and_flags_follow_the_content() {
    use opal_core::store::Flag;
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"same");
    let copy = seed(&s, &src, "b/a-copy.png", b"same");
    assert_eq!(h, copy);
    s.set_rating(std::slice::from_ref(&h), 4).unwrap();
    s.set_flag(std::slice::from_ref(&h), Flag::Pick).unwrap();
    for r in s.images_for_hash(&h).unwrap() {
        assert_eq!((r.rating, r.flag), (4, Flag::Pick), "{}", r.file.rel_path);
    }
    s.set_rating(std::slice::from_ref(&h), 9).unwrap(); // clamped
    s.set_flag(std::slice::from_ref(&h), Flag::None).unwrap();
    let r = &s.images_for_hash(&h).unwrap()[0];
    assert_eq!((r.rating, r.flag), (5, Flag::None));
}

#[test]
fn smart_albums_keep_their_query() {
    let (s, _) = store_with_source(std::path::Path::new("/lib"));
    let id = s.create_smart_album("Summer picks", "picks last summer").unwrap();
    s.create_smart_album("Five stars", "5 stars").unwrap();
    let all = s.smart_albums().unwrap();
    assert_eq!(all.iter().map(|a| (a.name.as_str(), a.query.as_str())).collect::<Vec<_>>(), [("Five stars", "5 stars"), ("Summer picks", "picks last summer")]);
    s.rename_smart_album(id, "Best of summer").unwrap();
    s.delete_smart_album(all[0].id).unwrap();
    let left = s.smart_albums().unwrap();
    assert_eq!((left.len(), left[0].name.as_str()), (1, "Best of summer"));
}

#[test]
fn tags_are_per_content_case_insensitive_and_counted() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    let b = seed(&s, &src, "b.png", b"b");
    s.add_tags(&[a.clone(), b.clone()], &["Beach", " family "]).unwrap();
    s.add_tags(std::slice::from_ref(&a), &["beach", ""]).unwrap(); // same tag, other case; blanks ignored
    assert_eq!(s.tags_for(&a).unwrap(), ["Beach", "family"]);
    assert_eq!(s.all_tags().unwrap(), [("Beach".to_string(), 2), ("family".to_string(), 2)]);
    s.remove_tag(std::slice::from_ref(&b), "BEACH").unwrap();
    assert_eq!(s.tags_for(&b).unwrap(), ["family"]);
    assert_eq!(s.all_tags().unwrap()[0], ("Beach".to_string(), 1));
}

#[test]
fn files_marked_gone_leave_the_library_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = store_with_source(dir.path());
    seed(&store, &src, "a.png", b"a");
    seed(&store, &src, "b.png", b"b");
    assert_eq!(store.stats("txt", "img").unwrap().images, 2);
    let ids: Vec<_> = (1..=2).filter_map(|i| store.image(opal_core::types::ImageId(i)).unwrap()).map(|r| r.id).collect();
    store.mark_gone(&ids[..1]).unwrap();
    assert_eq!(store.stats("txt", "img").unwrap().images, 1);
}

#[test]
fn stats_count_only_the_models_in_use() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    s.mark_done(Stage::ImageEmbed, &a, "old-img").unwrap();
    s.mark_done(Stage::TextEmbed, &a, "old-txt").unwrap();
    let st = s.stats("txt", "img").unwrap();
    assert_eq!((st.text_done, st.image_done), (0, 0), "a pack switch redoes these");
    s.mark_done(Stage::ImageEmbed, &a, "img").unwrap();
    assert_eq!(s.stats("txt", "img").unwrap().image_done, 1);
}

/// Every kind of derived data for `h`, so a purge has something to remove.
fn derive(s: &Store, h: &opal_core::types::ContentHash) -> Vec<i64> {
    s.put_ocr(h, "vision", "hello world").unwrap();
    s.mark_done(Stage::Ocr, h, "vision").unwrap();
    s.put_vector(VecKind::Image, "img", h, &[1.0, 0.0]).unwrap();
    s.mark_done(Stage::ImageEmbed, h, "img").unwrap();
    s.put_thumb(h, 8, 8).unwrap();
    let face = opal_core::store::NewFace { rect: [0.1, 0.1, 0.2, 0.2], score: 0.9, vector: &[1.0, 0.0] };
    s.put_faces(h, &[face]).unwrap().0
}

#[test]
fn derived_data_of_content_gone_past_the_grace_is_purged_and_user_choices_stay() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    s.ensure_vec_table(VecKind::Image, "img", 2).unwrap();
    let gone = seed(&s, &src, "a.png", b"a");
    let kept = seed(&s, &src, "b.png", b"b");
    let faces = derive(&s, &gone);
    derive(&s, &kept);
    s.set_favorite(std::slice::from_ref(&gone), true).unwrap();
    s.mark_gone(&[s.images_for_hash(&gone).unwrap()[0].id.clone()]).unwrap();

    let within_grace = s.purge_orphans(3600).unwrap();
    assert!(within_grace.hashes.is_empty() && within_grace.faces.is_empty(), "a folder removed by mistake is re-added for free");
    assert!(s.ocr_text(&gone).unwrap().is_some());

    let purged = s.purge_orphans(0).unwrap();
    assert_eq!((purged.hashes, purged.faces), (vec![gone.clone()], faces));
    assert_eq!(s.ocr_text(&gone).unwrap(), None);
    assert!(s.fts(&words(&["hello"]), 10).unwrap().iter().all(|(h, _)| *h != gone));
    assert_eq!(s.vector(VecKind::Image, "img", &gone).unwrap(), None);
    assert_eq!(s.thumb_size(&gone).unwrap(), None);
    assert!(s.ocr_text(&kept).unwrap().is_some() && s.vector(VecKind::Image, "img", &kept).unwrap().is_some());

    seed(&s, &src, "a.png", b"a"); // the photo comes back: the user's choice is still there, the work is redone
    assert!(s.images_for_hash(&gone).unwrap()[0].favorite);
    assert_eq!(s.pending(Stage::ImageEmbed, "img", 10).unwrap().len(), 1);
}

#[test]
fn content_that_comes_back_within_the_grace_is_not_purged() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    s.put_ocr(&h, "vision", "words").unwrap();
    s.mark_gone(&[s.images_for_hash(&h).unwrap()[0].id.clone()]).unwrap();
    s.purge_orphans(3600).unwrap();
    seed(&s, &src, "moved/a.png", b"a");
    assert!(s.purge_orphans(0).unwrap().hashes.is_empty());
    assert!(s.ocr_text(&h).unwrap().is_some());
}

#[test]
fn an_offline_drive_keeps_its_derived_data() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    s.put_ocr(&h, "vision", "words").unwrap();
    s.set_source_online(&src, false).unwrap();
    assert!(s.purge_orphans(0).unwrap().hashes.is_empty());
}

#[test]
fn a_vector_table_no_photo_is_done_with_is_dropped() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let h = seed(&s, &src, "a.png", b"a");
    s.ensure_vec_table(VecKind::Image, "old", 2).unwrap();
    s.put_vector(VecKind::Image, "old", &h, &[1.0, 0.0]).unwrap();
    s.mark_done(Stage::ImageEmbed, &h, "old").unwrap();
    s.purge_orphans(0).unwrap();
    assert!(s.vector(VecKind::Image, "old", &h).unwrap().is_some(), "still the model of record for this photo");
    s.ensure_vec_table(VecKind::Image, "new", 2).unwrap();
    s.put_vector(VecKind::Image, "new", &h, &[0.0, 1.0]).unwrap();
    s.mark_done(Stage::ImageEmbed, &h, "new").unwrap();
    s.purge_orphans(0).unwrap();
    assert_eq!(s.vector(VecKind::Image, "old", &h).unwrap(), None);
    assert!(s.vector(VecKind::Image, "new", &h).unwrap().is_some());
}

#[test]
fn changes_mark_xmp_dirty() {
    use opal_core::store::NewFace;
    let s = Store::open_in_memory().unwrap();
    let src = s.add_source("lib", std::path::Path::new("/lib")).unwrap();
    let hs: Vec<_> = (0..4).map(|i| common::seed(&s, &src, &format!("{i}.png"), format!("x{i}").as_bytes())).collect();
    assert_eq!(s.xmp_dirty_count().unwrap(), 0);
    s.set_rating(&hs[..1], 3).unwrap();
    assert_eq!(s.xmp_dirty_count().unwrap(), 1);
    s.add_tags(&hs[1..2], &["beach"]).unwrap();
    s.set_note(&hs[2], "hello").unwrap();
    assert_eq!(s.xmp_dirty_count().unwrap(), 3);
    let take = |s: &Store| {
        let hs = s.pending_xmp(100).unwrap();
        for h in &hs {
            s.finish_xmp(h, &s.xmp_props(h).unwrap()).unwrap();
        }
        hs.len()
    };
    assert_eq!(take(&s), 3);
    assert_eq!(take(&s), 0);
    let v = [1.0f32, 0.0, 0.0, 0.0];
    for h in &hs[..3] {
        s.put_faces(h, &[NewFace { rect: [0.1, 0.1, 0.2, 0.2], score: 0.9, vector: &v }]).unwrap();
    }
    s.regroup_faces().unwrap();
    take(&s);
    let p = s.people().unwrap()[0].id;
    s.name_person(p, Some("Maya")).unwrap();
    assert_eq!(take(&s), 3, "naming someone dirties every photo they are in");
}

#[test]
fn notes_are_searchable() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    let b = seed(&s, &src, "b.png", b"b");
    s.put_ocr(&a, "fake", "sunset over grandma's house").unwrap();
    s.put_ocr(&b, "fake", "nothing here").unwrap();
    s.set_note(&a, "grandma birthday").unwrap();
    let q = |w: &str| s.fts(&FtsQuery { words: vec![w.into()], ..Default::default() }, 10).unwrap().into_iter().map(|(h, _)| h).collect::<Vec<_>>();
    assert_eq!(q("birthday"), vec![a.clone()], "a note alone matches");
    assert_eq!(q("grandma"), vec![a.clone()], "matching words and note returns the photo once");
    s.set_note(&a, "").unwrap();
    assert!(q("birthday").is_empty(), "a removed note no longer matches");
    s.set_note(&b, "hi").unwrap();
    assert_eq!(q("hi"), vec![b], "short words match notes too");
}

#[test]
fn indexing_takes_the_newest_photos_first() {
    let store = opal_core::store::Store::open_in_memory().unwrap();
    let src = store.add_source("lib", std::path::Path::new("/lib")).unwrap();
    // Added oldest first (the scan's order), dated by file time: 2019, 2024, 2021.
    for (rel, mtime) in [("old.jpg", 1_550_000_000), ("new.jpg", 1_710_000_000), ("mid.jpg", 1_620_000_000)] {
        let h = opal_core::types::ContentHash::from_bytes(rel.as_bytes());
        store.upsert_image(&opal_core::store::ImageFile { source_id: src.clone(), rel_path: rel.into(), content_hash: h, size: 1, mtime, width: Some(10), height: Some(10) }).unwrap();
    }
    let order: Vec<String> = store.pending(opal_core::types::Stage::Ocr, "m", 10).unwrap().iter().map(|w| w.abs_path.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(order, ["new.jpg", "mid.jpg", "old.jpg"], "search is useful early for the photos people look for most");
}
