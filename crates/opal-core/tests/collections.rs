mod common;
use common::{seed, store_with_source};
use opal_core::store::View;
use std::path::Path;

#[test]
fn favorite_is_per_content_and_idempotent() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    seed(&s, &src, "copy/a.png", b"a");
    seed(&s, &src, "b.png", b"b");
    s.set_favorite(std::slice::from_ref(&a), true).unwrap();
    s.set_favorite(std::slice::from_ref(&a), true).unwrap();
    let favs = s.page(&View::Favorites, 0, 10).unwrap();
    assert_eq!(favs.len(), 1);
    assert!(favs[0].favorite);
    assert!(s.page(&View::All, 0, 10).unwrap().iter().any(|r| r.favorite && r.file.content_hash == a));
    s.set_favorite(&[a], false).unwrap();
    assert!(s.page(&View::Favorites, 0, 10).unwrap().is_empty());
}

#[test]
fn album_lifecycle() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    let id = s.create_album("Grief").unwrap();
    s.add_to_album(id, &[a.clone(), a.clone()]).unwrap();
    s.add_to_album(id, std::slice::from_ref(&a)).unwrap();
    let albums = s.albums().unwrap();
    assert_eq!((albums[0].name.as_str(), albums[0].count, albums[0].cover.clone()), ("Grief", 1, Some(a.clone())));
    assert_eq!(s.albums_for(&a).unwrap(), vec![id]);
    s.rename_album(id, "Loss").unwrap();
    assert_eq!(s.albums().unwrap()[0].name, "Loss");
    assert_eq!(s.page(&View::Album(id), 0, 10).unwrap().len(), 1);
    s.remove_from_album(id, &[a]).unwrap();
    assert!(s.page(&View::Album(id), 0, 10).unwrap().is_empty());
    s.delete_album(id).unwrap();
    assert!(s.albums().unwrap().is_empty());
}

#[test]
fn views_filter_by_folder() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let other = s.add_source("other", Path::new("/other")).unwrap();
    seed(&s, &src, "a.png", b"a");
    seed(&s, &other, "b.png", b"b");
    assert_eq!(s.page(&View::Folder(other.clone()), 0, 10).unwrap().len(), 1);
    assert_eq!(s.page(&View::All, 0, 10).unwrap().len(), 2);
    assert_eq!(s.page(&View::Recent, 0, 10).unwrap().len(), 2);
}
