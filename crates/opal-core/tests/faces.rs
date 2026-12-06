use opal_core::faces::{group, nms, similarity, yunet_decode, Detection, Grouping, Seen};

#[test]
fn similarity_recovers_a_known_turn_scale_and_shift() {
    // q = 2·R(30°)·p + (5, -3)
    let (c, s) = (2.0 * 30f32.to_radians().cos(), 2.0 * 30f32.to_radians().sin());
    let src = [[0.0, 0.0], [10.0, 0.0], [5.0, 5.0], [1.0, 9.0], [9.0, 9.0]];
    let dst = src.map(|[x, y]| [c * x - s * y + 5.0, s * x + c * y - 3.0]);
    let m = similarity(&src, &dst);
    let want = [[c, -s, 5.0], [s, c, -3.0]];
    for r in 0..2 {
        for k in 0..3 {
            assert!((m[r][k] - want[r][k]).abs() < 1e-4, "{m:?}");
        }
    }
}

/// One stride-8 head on a 16×16 input (2×2 cells), with a face centred in cell (row 1, col 0).
#[test]
fn yunet_heads_decode_to_boxes_and_landmarks_in_pixels() {
    let mut cls = vec![0.0; 4];
    let mut obj = vec![0.0; 4];
    let mut bbox = vec![0.0; 16];
    let mut kps = vec![0.0; 40];
    let idx = 2; // row 1 · 2 cols + col 0
    cls[idx] = 0.81;
    obj[idx] = 1.0;
    bbox[idx * 4..idx * 4 + 4].copy_from_slice(&[0.5, 0.5, 0.0, 1f32.ln()]); // centre (4, 12), 8×8
    kps[idx * 10] = 0.25; // first landmark at ((0.25 + 0)·8, (0 + 1)·8)
    let found = yunet_decode(16, &[(8, &cls, &obj, &bbox, &kps)], 0.5);
    assert_eq!(found.len(), 1);
    let d = &found[0];
    assert!((d.score - 0.9).abs() < 1e-5);
    assert_eq!(d.rect, [0.0, 8.0, 8.0, 8.0]);
    assert_eq!(d.landmarks[0], [2.0, 8.0]);
    assert!(yunet_decode(16, &[(8, &cls, &obj, &bbox, &kps)], 0.95).is_empty());
}

#[test]
fn overlapping_boxes_keep_only_the_surest() {
    let d = |x: f32, score: f32| Detection { rect: [x, 0.0, 10.0, 10.0], landmarks: [[0.0; 2]; 5], score };
    let kept = nms(vec![d(0.0, 0.8), d(1.0, 0.95), d(30.0, 0.7)], 0.3);
    let xs: Vec<f32> = kept.iter().map(|k| k.rect[0]).collect();
    assert_eq!(xs, vec![1.0, 30.0]);
}

fn unit(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter().map(|x| x / n).collect()
}

/// A face near `axis` (small wobble on another axis), as a 4-d unit vector.
fn near(axis: usize, wobble: f32) -> Vec<f32> {
    let mut v = vec![0.0; 4];
    v[axis] = 1.0;
    v[(axis + 1) % 4] = wobble;
    unit(&v)
}

fn seen(id: i64, person: Option<i64>, vector: Vec<f32>) -> Seen {
    Seen { id, person, not: vec![], vector }
}

#[test]
fn new_faces_join_the_person_they_look_like() {
    let faces = vec![seen(1, Some(7), near(0, 0.0)), seen(2, Some(7), near(0, 0.1)), seen(3, None, near(0, 0.15)), seen(4, None, near(2, 0.0))];
    let g = group(&faces, 0.6, 3);
    assert_eq!(g, Grouping { joins: vec![(3, 7)], new_people: vec![] });
}

#[test]
fn a_face_never_rejoins_a_person_the_user_took_it_from() {
    let mut f = seen(3, None, near(0, 0.1));
    f.not = vec![7];
    let faces = vec![seen(1, Some(7), near(0, 0.0)), f];
    assert_eq!(group(&faces, 0.6, 3).joins, vec![]);
}

#[test]
fn enough_alike_strangers_become_a_new_person_and_a_few_do_not() {
    let faces = vec![
        seen(1, None, near(1, 0.0)),
        seen(2, None, near(1, 0.1)),
        seen(3, None, near(1, -0.1)),
        seen(4, None, near(3, 0.0)),
        seen(5, None, near(3, 0.1)),
    ];
    let g = group(&faces, 0.6, 3);
    assert_eq!(g.joins, vec![]);
    assert_eq!(g.new_people, vec![vec![1, 2, 3]]);
}
