//! People: faces found while indexing, grouped, named, merged and corrected.
mod common;
use std::path::Path;

use opal_core::embed::{FakeImageEmbedder, FakeTextEmbedder};
use opal_core::faces::{FaceFinder, FoundFace};
use opal_core::jobs::{FacePass, Gate, Tier1};
use opal_core::library::{scan_source, CancelToken};
use opal_core::ocr::FakeOcr;
use opal_core::store::Store;
use opal_core::types::{ContentHash, Stage};

/// Faces by file name: `alice…` has Alice, `bob…` Bob, `both…` the two of them, anything else nobody.
/// An edited copy (`<hash>-e….jpg`) is known by the name of the photo with that hash.
struct Names(std::collections::HashMap<String, String>);

fn face(axis: usize, x: f32) -> FoundFace {
    let mut vector = vec![0.0; 4];
    vector[axis] = 1.0;
    FoundFace { rect: [x, 0.2, 0.2, 0.3], score: 0.95, vector, crop: image::RgbImage::new(8, 8) }
}

impl FaceFinder for Names {
    fn model_id(&self) -> &str {
        "names"
    }
    fn find(&self, path: &Path) -> opal_core::error::Result<Vec<FoundFace>> {
        let file = path.file_name().unwrap().to_string_lossy();
        let name = file.split("-e").next().and_then(|h| self.0.get(h)).cloned().unwrap_or_else(|| file.to_string());
        Ok(match () {
            _ if name.starts_with("alice") => vec![face(0, 0.4)],
            _ if name.starts_with("bob") => vec![face(1, 0.4)],
            _ if name.starts_with("both") => vec![face(1, 0.6), face(0, 0.1)],
            _ => vec![],
        })
    }
}

fn hash_of(store: &Store, name: &str) -> ContentHash {
    store.recent_images(100).unwrap().into_iter().find(|r| r.file.rel_path == name).unwrap().file.content_hash
}

#[test]
fn faces_become_people_who_can_be_named_merged_and_corrected() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    for (i, name) in ["alice1", "alice2", "alice3", "alice4", "bob1", "bob2", "bob3", "both", "nobody"].iter().enumerate() {
        common::write_png(&root.join(format!("{name}.png")), 20, 20, i as u8 * 20);
    }
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    let crops = dir.path().join("faces");
    let names = Names(store.recent_images(100).unwrap().into_iter().map(|r| (r.file.content_hash.0, r.file.rel_path)).collect());
    let (text, image) = (FakeTextEmbedder { dim: 8 }, FakeImageEmbedder { dim: 8 });
    let index = || {
        let faces = Some(FacePass { finder: &names, crops: &crops });
        Tier1 { store: &store, ocr: &FakeOcr(Default::default()), text: &text, image: &image, faces, gate: &|| Gate::Go }.run(&CancelToken::new(), &|_| {}).unwrap()
    };
    assert_eq!(index().faces_read, 9);
    assert_eq!(std::fs::read_dir(&crops).unwrap().count(), 9, "a small picture per face");

    let people = store.people().unwrap();
    assert_eq!(people.iter().map(|p| (p.name.clone(), p.photos)).collect::<Vec<_>>(), [(None, 5), (None, 4)]);
    let (alice, bob) = (people[0].id, people[1].id);

    assert_eq!(store.name_person(bob, Some(" Bob ")).unwrap(), bob);
    assert_eq!(store.people().unwrap()[0].name.as_deref(), Some("Bob"), "named people come first");
    let both = store.faces_in(&hash_of(&store, "both.png")).unwrap();
    assert_eq!(both.iter().map(|f| (f.person, f.name.clone())).collect::<Vec<_>>(), [(Some(alice), None), (Some(bob), Some("Bob".into()))], "left to right");

    // Undoing "This isn't them" puts back exactly the faces it took, and forgets that they weren't them.
    let taken = store.remove_from_person(alice, &[hash_of(&store, "alice1.png")]).unwrap();
    assert_eq!(taken.len(), 1);
    store.restore_person(alice, None, false, &taken).unwrap();
    store.regroup_faces().unwrap();
    assert_eq!(store.person_images(alice).unwrap().len(), 5);

    // "This isn't them" sticks, even when faces are grouped again.
    store.remove_from_person(alice, &[hash_of(&store, "alice1.png")]).unwrap();
    store.regroup_faces().unwrap();
    assert_eq!(store.person_images(alice).unwrap().len(), 4);

    // Their name finds them in search, on its own or beside other words.
    let found = |q: &str| {
        let plan = opal_core::search::parse_knowing(q, &store.person_names().unwrap());
        let mut names: Vec<String> = opal_core::search::filter_only(&store, &plan, 100).unwrap().into_iter().map(|h| h.rel_path).collect();
        names.sort();
        names
    };
    assert_eq!(found("bob"), ["bob1.png", "bob2.png", "bob3.png", "both.png"]);
    assert_eq!(found("person:bob"), found("Bob's"));

    // Giving a person a name someone already has makes them one person.
    let alice_faces = store.person_faces(alice).unwrap();
    assert_eq!(store.name_person(alice, Some("bob")).unwrap(), bob);
    assert_eq!(store.people().unwrap().iter().map(|p| (p.id, p.photos)).collect::<Vec<_>>(), [(bob, 7)], "photos with both count once");

    // Undoing that gives Alice back, under her own id, with only her faces.
    store.restore_person(alice, None, false, &alice_faces).unwrap();
    assert_eq!(store.people().unwrap().iter().map(|p| (p.id, p.photos)).collect::<Vec<_>>(), [(bob, 4), (alice, 4)]);
    store.name_person(alice, Some("bob")).unwrap();

    // Turning a photo looks for its faces again; nothing else is redone for faces.
    let h = hash_of(&store, "both.png");
    store.turn(std::slice::from_ref(&h), 1).unwrap();
    assert_eq!(store.pending(Stage::Faces, "names", 10).unwrap().len(), 1);
    index();
    assert_eq!(store.faces_in(&h).unwrap().len(), 2);
    assert_eq!(std::fs::read_dir(&crops).unwrap().count(), 9, "the old pictures of re-found faces are gone");
}
