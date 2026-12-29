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

mod refresh {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::common::{seed, store_with_source};
    use opal_core::embed::{ImageTextEmbedder, TextEmbedder};
    use opal_core::jobs::{refresh_themes, themes_basis};
    use opal_core::themes::VOCABULARY;
    use opal_core::types::VecKind;

    const DIM: usize = 256;

    fn axis(i: usize) -> Vec<f32> {
        (0..DIM).map(|d| if d == i { 1.0 } else { 0.0 }).collect()
    }

    /// Reads each phrase as its own direction: the phrase's place in the vocabulary.
    struct Phrases {
        calls: AtomicUsize,
    }

    impl Phrases {
        fn read(&self, text: &str) -> Vec<f32> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            // Theme phrases from the start, pet prompts from the end.
            let pet = || opal_core::pets::PROMPTS.iter().position(|(t, _)| *t == text).map(|i| DIM - 1 - i);
            axis(VOCABULARY.iter().position(|p| p.look == Some(text) || p.meaning == Some(text) || p.also.contains(&text)).or_else(pet).expect("a vocabulary phrase or pet prompt"))
        }
    }

    impl ImageTextEmbedder for Phrases {
        fn model_id(&self) -> &str {
            "img"
        }
        fn dim(&self) -> usize {
            DIM
        }
        fn embed_text(&self, q: &str) -> opal_core::error::Result<Vec<f32>> {
            Ok(self.read(q))
        }
    }

    impl TextEmbedder for Phrases {
        fn model_id(&self) -> &str {
            "txt"
        }
        fn dim(&self) -> usize {
            DIM
        }
        fn embed_documents(&self, texts: &[&str]) -> opal_core::error::Result<Vec<Vec<f32>>> {
            Ok(texts.iter().map(|t| self.read(t)).collect())
        }
        fn embed_query(&self, q: &str) -> opal_core::error::Result<Vec<f32>> {
            Ok(self.read(q))
        }
    }

    fn unit(v: Vec<f32>) -> Vec<f32> {
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        v.into_iter().map(|x| x / n).collect()
    }

    #[test]
    fn refresh_embeds_phrases_once_and_stores_themes() {
        let (s, src) = store_with_source(std::path::Path::new("/lib"));
        s.ensure_vec_table(VecKind::Image, "img", DIM).unwrap();
        let dogs = VOCABULARY.iter().position(|p| p.title == "Dogs").unwrap();
        let mut seed_n = 1u64;
        let mut noise = || {
            seed_n = seed_n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed_n >> 33) as f32 / (1u64 << 31) as f32) - 0.5
        };
        for i in 0..48 {
            let h = seed(&s, &src, &format!("{i}.png"), format!("{i}").as_bytes());
            // 8 dogs; the rest point nowhere in particular, far from every phrase.
            let v: Vec<f32> = (0..DIM).map(|d| if i < 8 && d == dogs { 2.0 + 0.2 * noise() } else if d >= 200 { noise() } else { 0.03 * noise() }).collect();
            s.put_vector(VecKind::Image, "img", &h, &unit(v)).unwrap();
        }
        let (look, meaning) = (Phrases { calls: AtomicUsize::new(0) }, Phrases { calls: AtomicUsize::new(0) });

        assert_eq!(refresh_themes(&s, &look, &meaning).unwrap(), 1);
        let found = s.themes(&themes_basis("img", "txt")).unwrap();
        assert_eq!((found[0].title.as_str(), found[0].count), ("Dogs", 8));

        let calls = (look.calls.load(Ordering::SeqCst), meaning.calls.load(Ordering::SeqCst));
        assert!(calls.0 > 0 && calls.1 > 0);
        refresh_themes(&s, &look, &meaning).unwrap();
        assert_eq!((look.calls.load(Ordering::SeqCst), meaning.calls.load(Ordering::SeqCst)), calls, "phrases are read once per model");
    }
}

#[test]
fn hidden_themes_can_be_shown_again() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    s.put_themes("m", &[theme("Dogs", &[&a])]).unwrap();
    s.hide_theme("Dogs").unwrap();
    assert_eq!(s.unhide_themes().unwrap(), 1);
    assert_eq!(titles(&s, "m"), [("Dogs".to_string(), 1)]);
}

#[test]
fn undo_puts_a_removed_photo_back() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let (a, b) = (seed(&s, &src, "a.png", b"a"), seed(&s, &src, "b.png", b"b"));
    s.put_themes("m", &[theme("Dogs", &[&a, &b])]).unwrap();
    s.remove_from_theme("Dogs", std::slice::from_ref(&a)).unwrap();
    s.restore_to_theme("Dogs", std::slice::from_ref(&a)).unwrap();
    assert_eq!(titles(&s, "m"), [("Dogs".to_string(), 2)]);
}

#[test]
fn undo_shows_one_hidden_theme_again() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    s.put_themes("m", &[theme("Dogs", &[&a]), theme("Cats", &[&a])]).unwrap();
    s.hide_theme("Dogs").unwrap();
    s.hide_theme("Cats").unwrap();
    s.unhide_theme("Dogs").unwrap();
    assert_eq!(titles(&s, "m"), [("Dogs".to_string(), 1)], "Cats stays hidden");
}
