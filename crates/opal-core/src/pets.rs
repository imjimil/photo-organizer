//! Pets: whether a photo is of a dog or a cat, from its image vector alone. Each photo is read against pet prompts
//! and against what else photos usually are; a pet must win by a margin, tuned on COCO's dog and cat labels
//! (DESIGN.md, Pets). Per photo, so it works in any library size.

/// What a pet photo shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pet {
    Dog,
    Cat,
}

impl Pet {
    pub fn as_str(self) -> &'static str {
        match self {
            Pet::Dog => "dog",
            Pet::Cat => "cat",
        }
    }

    pub fn parse(s: &str) -> Option<Pet> {
        match s {
            "dog" => Some(Pet::Dog),
            "cat" => Some(Pet::Cat),
            _ => None,
        }
    }
}

/// Prompts for the image model's text tower, and the pet each one means (`None`: something else).
pub const PROMPTS: &[(&str, Option<Pet>)] = &[
    ("a photo of a dog", Some(Pet::Dog)),
    ("a photo of a puppy", Some(Pet::Dog)),
    ("a photo of a cat", Some(Pet::Cat)),
    ("a photo of a kitten", Some(Pet::Cat)),
    ("a photo of a person", None),
    ("a photo of a group of people", None),
    ("a photo of food on a table", None),
    ("a photo of a landscape", None),
    ("a photo of a city street", None),
    ("a photo of a room in a house", None),
    ("a photo of a car or a bus", None),
    ("a photo of a horse", None),
    ("a photo of a bird", None),
    ("a photo of a wild animal", None),
    ("a photo of a stuffed animal toy", None),
    ("a screenshot of a phone or computer screen", None),
    ("a photo of text on a page", None),
];

/// How far the best pet prompt must beat the best other prompt (cosine), tuned on COCO (DESIGN.md, Pets).
pub const MARGIN: f32 = 0.01;

/// The pet `image` (L2-normalized) shows, if a pet prompt beats every other prompt by `margin`. `prompts[i]` is
/// [`PROMPTS`]`[i]` read by the same model, L2-normalized.
pub fn classify(image: &[f32], prompts: &[Vec<f32>], margin: f32) -> Option<Pet> {
    let cos = |p: &Vec<f32>| image.iter().zip(p).map(|(a, b)| a * b).sum::<f32>();
    let (mut pet, mut other) = ((f32::NEG_INFINITY, None), f32::NEG_INFINITY);
    for ((_, means), p) in PROMPTS.iter().zip(prompts) {
        let c = cos(p);
        match means {
            Some(m) if c > pet.0 => pet = (c, Some(*m)),
            Some(_) => {}
            None => other = other.max(c),
        }
    }
    pet.1.filter(|_| pet.0 - other >= margin)
}
