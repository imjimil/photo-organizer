mod common;
use common::{seed, store_with_source};
use opal_core::search::similar;
use opal_core::types::VecKind;

fn unit(v: [f32; 3]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter().map(|x| x / n).collect()
}

const QUOTE: &str = "twenty words that say something about grief and how the house stays quiet long after everyone else has gone back home";

#[test]
fn a_shared_sign_is_not_similarity() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let [a, b, c, q] = ["a", "b", "c", "q"].map(|n| seed(&s, &src, n, n.as_bytes()));
    s.ensure_vec_table(VecKind::Image, "img", 3).unwrap();
    s.ensure_vec_table(VecKind::TextQuote, "txt", 3).unwrap();
    // A and B both say EXIT and look nothing alike; C looks a little like A and says nothing; Q is a quote.
    for (h, look, text) in [(&a, [1.0, 0.0, 0.0], "EXIT"), (&b, [0.0, 1.0, 0.0], "EXIT"), (&c, [0.8, 0.0, 0.6], ""), (&q, [0.0, 0.6, 0.8], QUOTE)] {
        s.put_vector(VecKind::Image, "img", h, &unit(look)).unwrap();
        s.put_ocr(h, "fake", text).unwrap();
        if !text.is_empty() {
            s.put_vector(VecKind::TextQuote, "txt", h, &unit([1.0, 0.0, 0.0])).unwrap();
        }
    }
    assert_eq!(similar(&s, "txt", "img", &a, 3).unwrap()[0].0, c);
    // From the quote's side: a sign's few words don't make it like the quote.
    assert_eq!(similar(&s, "txt", "img", &q, 3).unwrap()[0].0, b, "nearest by look alone");
}

#[test]
fn similar_ranks_by_both_vectors() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|n| seed(&s, &src, n, n.as_bytes()));
    s.ensure_vec_table(VecKind::Image, "img", 3).unwrap();
    s.ensure_vec_table(VecKind::TextQuote, "txt", 3).unwrap();
    // B looks like A; C means the same as A; D is far on both.
    for (h, i, t) in [(&a, [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]), (&b, [0.95, 0.05, 0.0], [0.0, 0.0, 1.0]), (&c, [0.0, 0.0, 1.0], [0.96, 0.04, 0.0]), (&d, [0.0, 1.0, 0.0], [0.0, 1.0, 0.0])] {
        s.put_vector(VecKind::Image, "img", h, &unit(i)).unwrap();
        s.put_vector(VecKind::TextQuote, "txt", h, &unit(t)).unwrap();
    }
    for h in [&a, &b, &c, &d] {
        s.put_ocr(h, "fake", QUOTE).unwrap();
    }
    let got: Vec<_> = similar(&s, "txt", "img", &a, 3).unwrap().into_iter().map(|x| x.0).collect();
    assert!(!got.contains(&a));
    let pos = |h| got.iter().position(|g| g == h).unwrap();
    assert!(pos(&b) < pos(&d) && pos(&c) < pos(&d), "{got:?}");
}

#[test]
fn similar_without_vectors_is_empty() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a", b"a");
    assert!(similar(&s, "txt", "img", &a, 5).unwrap().is_empty());
}

#[test]
fn stored_vector_roundtrips() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let a = seed(&s, &src, "a", b"a");
    s.ensure_vec_table(VecKind::Image, "img", 3).unwrap();
    s.put_vector(VecKind::Image, "img", &a, &[0.6, 0.8, 0.0]).unwrap();
    assert_eq!(s.vector(VecKind::Image, "img", &a).unwrap(), Some(vec![0.6, 0.8, 0.0]));
    assert_eq!(s.vector(VecKind::TextQuote, "txt", &a).unwrap(), None);
}
