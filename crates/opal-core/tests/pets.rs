use opal_core::pets::{classify, Pet, PROMPTS};

/// A unit vector along axis `i` of `n`, nudged toward axis `j` by `w`.
fn v(n: usize, i: usize, j: usize, w: f32) -> Vec<f32> {
    let mut x = vec![0.0; n];
    x[i] = 1.0;
    x[j] += w;
    let norm = x.iter().map(|a| a * a).sum::<f32>().sqrt();
    x.into_iter().map(|a| a / norm).collect()
}

#[test]
fn a_pet_must_beat_every_other_reading_by_the_margin() {
    let n = PROMPTS.len();
    let prompts: Vec<Vec<f32>> = (0..n).map(|i| v(n, i, i, 0.0)).collect();
    let dog = PROMPTS.iter().position(|p| p.1 == Some(Pet::Dog)).unwrap();
    let cat = PROMPTS.iter().position(|p| p.1 == Some(Pet::Cat)).unwrap();
    let person = PROMPTS.iter().position(|p| p.1.is_none()).unwrap();
    assert_eq!(classify(&v(n, dog, person, 0.1), &prompts, 0.05), Some(Pet::Dog), "clearly a dog");
    assert_eq!(classify(&v(n, cat, dog, 0.2), &prompts, 0.05), Some(Pet::Cat), "a cat, with a dog's look about it");
    assert_eq!(classify(&v(n, person, dog, 0.9), &prompts, 0.05), None, "a person with a dog in the frame isn't enough");
    assert_eq!(classify(&v(n, dog, person, 0.97), &prompts, 0.05), None, "too close to call");
}

mod common;

#[test]
fn pets_is_a_media_type_and_a_search_filter() {
    use opal_core::search::{filter_only, kind_counts, parse, Kind};
    let (store, src) = common::store_with_source(std::path::Path::new("/lib"));
    let dog = common::seed(&store, &src, "dog.jpg", b"dog");
    let cat = common::seed(&store, &src, "cat.jpg", b"cat");
    common::seed(&store, &src, "tree.jpg", b"tree");
    store.put_pets(&[(dog, Pet::Dog), (cat, Pet::Cat)]).unwrap();
    assert!(kind_counts(&store).unwrap().contains(&(Kind::Pet, 2)));
    let plan = parse("pets");
    assert!(plan.kinds.contains(&Kind::Pet), "\"pets\" is understood as the filter");
    let mut found: Vec<String> = filter_only(&store, &plan, 10).unwrap().into_iter().map(|h| h.rel_path).collect();
    found.sort();
    assert_eq!(found, ["cat.jpg", "dog.jpg"]);
    // Found again with another model: the old answers go.
    store.put_pets(&[]).unwrap();
    assert!(filter_only(&store, &plan, 10).unwrap().is_empty());
}
