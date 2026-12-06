//! Checks face recognition on LFW-style pairs and shows how each cosine threshold splits them:
//! `cargo run --release --example face_pairs -- yunet.onnx sface.onnx lfw_dir pairs.txt`.
//! A pairs file has a count line, then `name a b` (same person) or `name a other b` (two people).
use std::path::Path;

use opal_core::faces::{group, FaceFinder, FaceNets, Seen};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [det, rec, dir, pairs] = &args[..] else { panic!("usage: face_pairs <yunet.onnx> <sface.onnx> <lfw dir> <pairs.txt>") };
    let nets = FaceNets::load(Path::new(det), Path::new(rec)).expect("load models");
    let photo = |name: &str, n: &str| Path::new(dir).join(name).join(format!("{name}_{:04}.jpg", n.parse::<u32>().unwrap()));
    // The face nearest the middle: LFW centres the person it is about.
    let face = |p: &Path| {
        let found = nets.find(p).ok()?;
        found.into_iter().min_by(|a, b| {
            let off = |r: [f32; 4]| (r[0] + r[2] / 2.0 - 0.5).abs() + (r[1] + r[3] / 2.0 - 0.5).abs();
            off(a.rect).total_cmp(&off(b.rect))
        })
    };
    let (mut same, mut diff, mut missed) = (Vec::new(), Vec::new(), 0);
    for line in std::fs::read_to_string(pairs).expect("pairs file").lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        let (a, b, is_same) = match f[..] {
            [n, a, b] => (photo(n, a), photo(n, b), true),
            [n, a, m, b] => (photo(n, a), photo(m, b), false),
            _ => continue,
        };
        let (Some(x), Some(y)) = (face(&a), face(&b)) else {
            missed += 1;
            continue;
        };
        let cos: f32 = x.vector.iter().zip(&y.vector).map(|(p, q)| p * q).sum();
        if is_same { same.push(cos) } else { diff.push(cos) }
    }
    println!("pairs: {} same, {} different, {missed} without a face found", same.len(), diff.len());
    // A library groups every face: people with four or more photos, among strangers with one.
    let (mut seen, mut who, mut score) = (Vec::new(), Vec::new(), Vec::new());
    for (n, p) in std::fs::read_dir(dir).expect("lfw dir").filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).enumerate() {
        let mut files: Vec<_> = std::fs::read_dir(&p).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).collect();
        files.sort();
        if files.len() < 4 {
            files.truncate(1);
        }
        for f in files.iter().take(60) {
            if let Some(face) = face(f) {
                seen.push(Seen { id: seen.len() as i64, person: None, not: vec![], vector: face.vector });
                who.push(if files.len() >= 4 { n as i64 } else { -1 - n as i64 });
                score.push(face.score);
            }
        }
    }
    let mut order: Vec<usize> = (0..seen.len()).collect();
    order.sort_by(|&a, &b| score[b].total_cmp(&score[a]));
    let ordered: Vec<Seen> = order.iter().map(|&i| seen[i].clone()).collect();
    let same_pairs: usize = {
        let mut c = std::collections::HashMap::new();
        who.iter().filter(|&&w| w >= 0).for_each(|w| *c.entry(*w).or_insert(0usize) += 1);
        c.values().map(|n| n * (n - 1) / 2).sum()
    };
    println!("{} faces, {} of people with 4+ photos", seen.len(), who.iter().filter(|&&w| w >= 0).count());
    for t in [0.35, 0.4, 0.45, 0.5, 0.55] {
        let g = group(&ordered, t, 3);
        let (mut right, mut wrong) = (0usize, 0usize);
        for members in &g.new_people {
            for (a, &x) in members.iter().enumerate() {
                for &y in &members[a + 1..] {
                    if who[x as usize] == who[y as usize] { right += 1 } else { wrong += 1 }
                }
            }
        }
        println!(
            "join ≥ {t}: {} people; pairs kept together {:.1}%, wrongly together {:.2}% of grouped pairs",
            g.new_people.len(),
            right as f32 / same_pairs as f32 * 100.0,
            wrong as f32 / (right + wrong).max(1) as f32 * 100.0
        );
    }
    for t in [0.25, 0.3, 0.363, 0.4, 0.45, 0.5, 0.55, 0.6] {
        let tp = same.iter().filter(|&&c| c >= t).count() as f32 / same.len() as f32;
        let fp = diff.iter().filter(|&&c| c >= t).count() as f32 / diff.len() as f32;
        let acc = (same.iter().filter(|&&c| c >= t).count() + diff.iter().filter(|&&c| c < t).count()) as f32 / (same.len() + diff.len()) as f32;
        println!("cos ≥ {t:.3}: same matched {:5.1}%  strangers matched {:5.2}%  accuracy {:5.1}%", tp * 100.0, fp * 100.0, acc * 100.0);
    }
}
