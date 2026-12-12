mod common;
use common::{seed, store_with_source};
use opal_core::library::dupes::{duplicate_groups, trash_plan, NEAR_DUP};
use opal_core::store::{ImageFile, Store};
use opal_core::types::{ContentHash, SourceId, VecKind};

const M: &str = "img";

fn unit(v: [f32; 3]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter().map(|x| x / n).collect()
}

/// A distinct image of `w`x`h` with OCR `text` and image vector `v`.
fn image(s: &Store, src: &SourceId, name: &str, w: u32, text: &str, v: [f32; 3]) -> ContentHash {
    let h = ContentHash::from_bytes(name.as_bytes());
    s.upsert_image(&ImageFile { source_id: src.clone(), rel_path: name.into(), content_hash: h.clone(), size: 1, mtime: 1, width: Some(w), height: Some(w) })
        .unwrap();
    s.put_ocr(&h, "t", text).unwrap();
    s.ensure_vec_table(VecKind::Image, M, 3).unwrap();
    s.put_vector(VecKind::Image, M, &h, &unit(v)).unwrap();
    h
}

#[test]
fn exact_copies_group() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    seed(&s, &src, "a.png", b"same");
    seed(&s, &src, "copy of a.png", b"same");
    seed(&s, &src, "other.png", b"other");
    let groups = duplicate_groups(&s, M, NEAR_DUP).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].members.len(), 2);
}

#[test]
fn near_dupes_need_same_text() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    image(&s, &src, "a", 100, "Keep going.", [1.0, 0.0, 0.0]);
    image(&s, &src, "b", 200, "keep going", [0.99, 0.01, 0.0]); // same words, cropped/resized
    image(&s, &src, "c", 100, "stop here", [0.99, 0.0, 0.01]); // same template, different quote
    let groups = duplicate_groups(&s, M, NEAR_DUP).unwrap();
    assert_eq!(groups.len(), 1);
    let names: Vec<_> = groups[0].members.iter().map(|m| m.file.rel_path.as_str()).collect();
    assert!(names.contains(&"a") && names.contains(&"b") && !names.contains(&"c"), "{names:?}");
}

#[test]
fn trash_plan_keeps_one() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    let small = image(&s, &src, "small", 100, "same words", [1.0, 0.0, 0.0]);
    image(&s, &src, "big", 400, "same words", [1.0, 0.0, 0.0]);
    s.set_favorite(&[small], true).unwrap();
    let g = &duplicate_groups(&s, M, NEAR_DUP).unwrap()[0];
    let plan = trash_plan(&s, g).unwrap();
    assert_eq!(plan.len(), 1);
    let trashed = s.image(plan[0].clone()).unwrap().unwrap();
    assert_eq!(trashed.file.rel_path, "big", "the favorite stays even though it is smaller");
}

#[test]
fn trash_plan_prefers_largest_without_collections() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    image(&s, &src, "small", 100, "x y z", [1.0, 0.0, 0.0]);
    image(&s, &src, "big", 400, "x y z", [1.0, 0.0, 0.0]);
    let g = &duplicate_groups(&s, M, NEAR_DUP).unwrap()[0];
    let plan = trash_plan(&s, g).unwrap();
    assert_eq!(s.image(plan[0].clone()).unwrap().unwrap().file.rel_path, "small");
}

#[test]
fn textless_near_dupes_need_tighter_match() {
    let (s, src) = store_with_source(std::path::Path::new("/lib"));
    image(&s, &src, "mood1", 100, "", [1.0, 0.0, 0.0]);
    image(&s, &src, "mood2", 100, "", [0.97, 0.24, 0.0]); // cos ≈ 0.97: same vibe, different photo
    assert!(duplicate_groups(&s, M, NEAR_DUP).unwrap().is_empty());
}

fn row(id: i64, path: &std::path::Path) -> opal_core::store::ImageRow {
    opal_core::store::ImageRow {
        live: None,
        raw: None,
        burst: 0,
        edit: Default::default(),
        id: opal_core::types::ImageId(id),
        file: ImageFile { source_id: SourceId("s".into()), rel_path: format!("{id}"), content_hash: ContentHash::from_bytes(b"x"), size: 1, mtime: 1, width: None, height: None },
        abs_path: path.to_path_buf(),
        thumb: None,
        favorite: false,
        taken_at: None,
        duration_ms: None,
        rating: 0,
        flag: Default::default(),
    }
}

#[test]
#[cfg(unix)] // needs a symlink; Windows symlinks require admin rights
fn trash_check_refuses_the_same_file_seen_twice() {
    use opal_core::library::dupes::{files_to_trash, DupGroup};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("q.png");
    std::fs::write(&file, b"x").unwrap();
    let alias = dir.path().join("alias.png");
    std::os::unix::fs::symlink(&file, &alias).unwrap();
    let groups = [DupGroup { members: vec![row(1, &file), row(2, &alias)] }];
    assert!(files_to_trash(&groups, &[vec![2]]).is_err(), "trashing the alias would remove the only copy");
}

#[test]
fn trash_check_counts_a_group_across_lists() {
    use opal_core::library::dupes::{files_to_trash, DupGroup};
    let dir = tempfile::tempdir().unwrap();
    let (a, b, c) = (dir.path().join("a"), dir.path().join("b"), dir.path().join("c"));
    for p in [&a, &b, &c] {
        std::fs::write(p, p.to_string_lossy().as_bytes()).unwrap();
    }
    let groups = [DupGroup { members: vec![row(1, &a), row(2, &b), row(3, &c)] }];
    assert!(files_to_trash(&groups, &[vec![1], vec![2, 3]]).is_err());
    let ok = files_to_trash(&groups, &[vec![1], vec![2]]).unwrap();
    assert_eq!(ok, vec![a, b]);
    assert!(files_to_trash(&groups, &[vec![9]]).is_err(), "unknown id");
}
