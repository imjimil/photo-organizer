//! People: faces found in photos (YuNet), each read into an identity vector (SFace), and grouped into people.
//! Grouping only ever adds: a face the user placed or took away is never moved back by it.
mod align;
mod detect;
mod nets;

use std::path::Path;

use rayon::prelude::*;

pub use align::{similarity, warp, TEMPLATE};
pub use detect::{nms, yunet_decode, Detection, Head};
pub use nets::FaceNets;

use crate::error::Result;

/// A face found in a photo.
#[derive(Clone, Debug)]
pub struct FoundFace {
    /// `[x, y, w, h]`, fractions of the (edited) picture.
    pub rect: [f32; 4],
    pub score: f32,
    /// Unit-length identity vector: two faces of one person point the same way.
    pub vector: Vec<f32>,
    /// A small square around the face, for showing it.
    pub crop: image::RgbImage,
}

/// Finds and reads faces.
pub trait FaceFinder: Send + Sync {
    fn model_id(&self) -> &str;
    fn find(&self, path: &Path) -> Result<Vec<FoundFace>>;
}

/// Cosine at or above which a face joins a person: compared with the mean of their faces, which is far
/// steadier than any one face (measured on LFW with `examples/face_pairs`).
pub const JOIN: f32 = 0.5;
/// Faces a group needs before it is shown as a person: fewer is likely a passer-by.
pub const MIN_NEW: usize = 3;

/// A face as grouping sees it.
#[derive(Clone, Debug)]
pub struct Seen {
    pub id: i64,
    pub person: Option<i64>,
    /// People the user said this face is not.
    pub not: Vec<i64>,
    pub vector: Vec<f32>,
}

/// What grouping decided: faces that join a person, and groups of faces that become new people.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grouping {
    pub joins: Vec<(i64, i64)>,
    pub new_people: Vec<Vec<i64>>,
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Places faces without a person, in the order given (surest first): each joins the person or new group whose
/// faces it looks most like on average, at `join` or more, else starts a new group. New groups of `min_new` or
/// more become people; smaller ones are left for the next run, when more photos may complete them.
/// Comparing with a group's mean, not its closest face, keeps two people from being chained together by one
/// pair of look-alike photos.
pub fn group(faces: &[Seen], join: f32, min_new: usize) -> Grouping {
    struct Cluster {
        person: Option<i64>,
        sum: Vec<f32>,
        norm: f32,
        members: Vec<i64>,
    }
    impl Cluster {
        fn add(&mut self, id: i64, v: &[f32]) {
            self.sum.iter_mut().zip(v).for_each(|(a, b)| *a += b);
            self.norm = dot(&self.sum, &self.sum).sqrt().max(f32::EPSILON);
            self.members.push(id);
        }
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    for f in faces {
        let Some(p) = f.person else { continue };
        let at = match clusters.iter().position(|c| c.person == Some(p)) {
            Some(i) => i,
            None => {
                clusters.push(Cluster { person: Some(p), sum: vec![0.0; f.vector.len()], norm: 1.0, members: vec![] });
                clusters.len() - 1
            }
        };
        clusters[at].add(-1, &f.vector); // members of known people are not reported again
    }
    for f in faces.iter().filter(|f| f.person.is_none()) {
        let best = clusters
            .par_iter()
            .with_min_len(256)
            .enumerate()
            .filter(|(_, c)| c.person.is_none_or(|p| !f.not.contains(&p)))
            .map(|(i, c)| (i, dot(&c.sum, &f.vector) / c.norm))
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        match best {
            Some((i, sim)) if sim >= join => clusters[i].add(f.id, &f.vector),
            _ => {
                let mut c = Cluster { person: None, sum: vec![0.0; f.vector.len()], norm: 1.0, members: vec![] };
                c.add(f.id, &f.vector);
                clusters.push(c);
            }
        }
    }
    let mut out = Grouping::default();
    for c in clusters {
        match c.person {
            Some(p) => out.joins.extend(c.members.into_iter().filter(|&id| id >= 0).map(|id| (id, p))),
            None if c.members.len() >= min_new => out.new_people.push(c.members),
            None => {}
        }
    }
    out
}
