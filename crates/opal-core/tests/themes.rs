mod common;
use common::{seed, store_with_source};
use opal_core::store::{Store, StoredTheme};
use opal_core::types::{ContentHash, Stage, VecKind};

fn theme(title: &str, members: &[&ContentHash]) -> StoredTheme {
    StoredTheme { title: title.into(), score: 1.0, members: members.iter().enumerate().map(|(i, h)| ((*h).clone(), 3.0 - i as f32)).collect() }
}

fn titles(s: &Store, basis: &str) -> Vec<(String, usize)> {
    s.themes(basis).unwrap().into_iter().map(|t| (t.title, t.count)).collect()
}

#[test]
fn phrase_vectors_round_trip_per_model() {
    let (s, _) = store_with_source(std::path::Path::new("/lib"));
    s.put_phrase_vectors("a", &[("a dog", vec![1.0, 0.0]), ("a cat", vec![0.0, 1.0])]).unwrap();
    s.put_phrase_vectors("b", &[("a dog", vec![0.5, 0.5])]).unwrap();
    let a = s.phrase_vectors("a").unwrap();
    assert_eq!((a.len(), &a["a cat"]), (2, &vec![0.0, 1.0]));
    assert_eq!(s.phrase_vectors("b").unwrap()["a dog"], vec![0.5, 0.5]);
    assert!(s.phrase_vectors("c").unwrap().is_empty());
}

#[test]
fn vectors_page_through_visible_content_only() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    assert!(s.vectors_after(VecKind::Image, "img", 0, 10).unwrap().is_empty(), "no table yet");
    s.ensure_vec_table(VecKind::Image, "img", 2).unwrap();
    let hs: Vec<ContentHash> = ["a", "b", "c"].iter().map(|n| seed(&s, &src, &format!("{n}.png"), n.as_bytes())).collect();
    for h in &hs {
        s.put_vector(VecKind::Image, "img", h, &[1.0, 0.0]).unwrap();
    }
    s.mark_gone(&[s.images_for_hash(&hs[1]).unwrap()[0].id.clone()]).unwrap();
    let first = s.vectors_after(VecKind::Image, "img", 0, 1).unwrap();
    assert_eq!((first.len(), &first[0].1, &first[0].2), (1, &hs[0], &vec![1.0, 0.0]));
    let second = s.vectors_after(VecKind::Image, "img", first[0].0, 1).unwrap();
    assert_eq!(second[0].1, hs[2], "the deleted photo is skipped");
    assert!(s.vectors_after(VecKind::Image, "img", second[0].0, 1).unwrap().is_empty());
}

#[test]
fn latest_embed_is_the_newest_done_row_of_the_model() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    assert_eq!(s.latest_embed(Stage::ImageEmbed, "img").unwrap(), None);
    let h = seed(&s, &src, "a.png", b"a");
    s.mark_done(Stage::ImageEmbed, &h, "img").unwrap();
    assert!(s.latest_embed(Stage::ImageEmbed, "img").unwrap().is_some());
    assert_eq!(s.latest_embed(Stage::ImageEmbed, "other").unwrap(), None);
    assert_eq!(s.latest_embed(Stage::TextEmbed, "img").unwrap(), None);
}

#[test]
fn themes_list_visible_members_with_a_cover() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let (a, b, c) = (seed(&s, &src, "a.png", b"a"), seed(&s, &src, "b.png", b"b"), seed(&s, &src, "c.png", b"c"));
    s.put_themes("m", &[theme("Dogs", &[&b, &a, &c]), theme("Cats", &[&c])]).unwrap();
    s.mark_gone(&[s.images_for_hash(&c).unwrap()[0].id.clone()]).unwrap();
    assert_eq!(titles(&s, "m"), [("Dogs".to_string(), 2)], "a theme with no visible photo is not listed");
    let dogs = &s.themes("m").unwrap()[0];
    assert_eq!(dogs.cover, s.images_for_hash(&b).unwrap()[0].id, "the best match is the cover");
    let ids: Vec<_> = [&b, &a].iter().map(|h| s.images_for_hash(h).unwrap()[0].id.clone()).collect();
    assert_eq!(s.theme_images("m", "Dogs").unwrap(), ids, "best match first");
}

#[test]
fn a_removed_photo_stays_removed_after_recompute() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let (a, b) = (seed(&s, &src, "a.png", b"a"), seed(&s, &src, "b.png", b"b"));
    s.put_themes("m", &[theme("Dogs", &[&a, &b])]).unwrap();
    s.remove_from_theme("Dogs", std::slice::from_ref(&a)).unwrap();
    s.put_themes("m", &[theme("Dogs", &[&a, &b])]).unwrap();
    assert_eq!(titles(&s, "m"), [("Dogs".to_string(), 1)]);
    assert_eq!(s.theme_images("m", "Dogs").unwrap(), [s.images_for_hash(&b).unwrap()[0].id.clone()]);
}

#[test]
fn a_hidden_theme_stays_hidden_after_recompute() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    s.put_themes("m", &[theme("Dogs", &[&a]), theme("Cats", &[&a])]).unwrap();
    s.hide_theme("Dogs").unwrap();
    s.put_themes("m", &[theme("Dogs", &[&a]), theme("Cats", &[&a])]).unwrap();
    assert_eq!(titles(&s, "m"), [("Cats".to_string(), 1)]);
}

#[test]
fn themes_keep_their_order_and_replace_the_last_set() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    s.put_themes("m", &[theme("Dogs", &[&a]), theme("Cats", &[&a])]).unwrap();
    assert_eq!(titles(&s, "m"), [("Dogs".to_string(), 1), ("Cats".to_string(), 1)]);
    s.put_themes("m", &[theme("Birds", &[&a])]).unwrap();
    assert_eq!(titles(&s, "m"), [("Birds".to_string(), 1)]);
}

#[test]
fn themes_of_another_model_are_not_listed() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    s.put_themes("m", &[theme("Dogs", &[&a])]).unwrap();
    assert!(s.themes("other").unwrap().is_empty());
    assert!(s.theme_images("other", "Dogs").unwrap().is_empty());
}

#[test]
fn purge_removes_theme_items_of_purged_content() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let (a, b) = (seed(&s, &src, "a.png", b"a"), seed(&s, &src, "b.png", b"b"));
    s.put_themes("m", &[theme("Dogs", &[&a, &b])]).unwrap();
    s.mark_gone(&[s.images_for_hash(&a).unwrap()[0].id.clone()]).unwrap();
    s.purge_orphans(0).unwrap();
    seed(&s, &src, "a.png", b"a"); // back, as new content: not in the theme until the next recompute
    assert_eq!(titles(&s, "m"), [("Dogs".to_string(), 1)]);
}
