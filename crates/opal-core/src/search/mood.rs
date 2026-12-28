//! How a search feels: sixteen moods, each with a sentence for how it looks (read by the image model) and one for
//! what words about it say (read by the text model). A query's moods lift photos that stand out for them.
//! Moods only rank results: they are never stored on a photo or shown as a judgement of one.

use crate::embed::{ImageTextEmbedder, TextEmbedder};
use crate::error::Result;
use crate::store::Store;

/// A query has at most this many moods: its closest.
const MAX_MOODS: usize = 3;
/// The most one mood can add before its strength, so a mood never drowns out what was asked for.
const CAP: f32 = 4.0;

pub struct Mood {
    pub name: &'static str,
    pub look: &'static str,
    pub words: &'static str,
}

pub const MOODS: [Mood; 16] = [
    Mood { name: "sad", look: "a sad, sorrowful, melancholic scene with muted colors", words: "sadness, sorrow and melancholy" },
    Mood { name: "exhausted", look: "a tired, worn out person slumped with their head in their hands", words: "exhaustion, burnout, a terrible day, being tired of everything" },
    Mood { name: "lonely", look: "a lonely scene, one person alone in an empty place", words: "loneliness, feeling alone even around people" },
    Mood { name: "grief", look: "a scene of mourning and loss, empty and quiet", words: "grief after losing someone, missing someone who is gone" },
    Mood { name: "heartbreak", look: "a heartbroken person crying", words: "heartbreak after a breakup, being hurt by love" },
    Mood { name: "anxious", look: "a tense, uneasy, anxious scene", words: "anxiety, worry and an overwhelmed mind" },
    Mood { name: "angry", look: "an angry, furious scene", words: "anger, rage and frustration" },
    Mood { name: "hopeful", look: "soft first light breaking through after darkness, a hopeful scene", words: "hope that things will get better after a hard time" },
    Mood { name: "calm", look: "a calm, peaceful, quiet scene", words: "calm, peace, quiet and rest" },
    Mood { name: "joyful", look: "people laughing, full of joy", words: "joy, happiness and laughter" },
    Mood { name: "love", look: "a tender, romantic, loving scene", words: "being in love and loving someone deeply" },
    Mood { name: "nostalgic", look: "a nostalgic scene with a faded, vintage, old memory look", words: "nostalgia, childhood and memories of the past" },
    Mood { name: "cozy", look: "a cozy, warm, comfortable scene indoors", words: "comfort, coziness and warmth at home" },
    Mood { name: "awe", look: "a vast, awe-inspiring view", words: "awe and wonder at the world" },
    Mood { name: "dreamy", look: "a dreamy, soft, hazy, blurred scene", words: "dreams, longing and daydreaming" },
    Mood { name: "eerie", look: "a dark, eerie, unsettling scene", words: "fear, dread and unease" },
];

/// The moods as the two models read them, in [`MOODS`] order.
#[derive(Clone, Debug, PartialEq)]
pub struct MoodVectors {
    pub look: Vec<Vec<f32>>,
    pub words: Vec<Vec<f32>>,
}

impl MoodVectors {
    /// Reads the sentences with the models once; after that they come from the store.
    pub fn load(store: &Store, text: &dyn TextEmbedder, image_text: &dyn ImageTextEmbedder) -> Result<MoodVectors> {
        Ok(MoodVectors {
            look: vectors(store, image_text.model_id(), MOODS.map(|m| m.look), |t| image_text.embed_text(t))?,
            words: vectors(store, text.model_id(), MOODS.map(|m| m.words), |t| text.embed_query(t))?,
        })
    }
}

fn vectors(store: &Store, model: &str, sentences: [&'static str; 16], embed: impl Fn(&str) -> Result<Vec<f32>>) -> Result<Vec<Vec<f32>>> {
    let mut cached = store.phrase_vectors(model)?;
    let missing: Vec<&str> = sentences.into_iter().filter(|t| !cached.contains_key(*t)).collect();
    if !missing.is_empty() {
        let read = missing.into_iter().map(|t| Ok((t, embed(t)?))).collect::<Result<Vec<_>>>()?;
        store.put_phrase_vectors(model, &read)?;
        cached.extend(read.into_iter().map(|(t, v)| (t.to_string(), v)));
    }
    Ok(sentences.iter().map(|t| cached[*t].clone()).collect())
}

/// The moods of a query as `(index, strength 0 to 1)`, strongest first; none for "a bicycle". `query` and `moods`
/// are the text model's unit vectors.
pub fn read_moods(query: &[f32], moods: &[Vec<f32>], floor: f32) -> Vec<(usize, f32)> {
    let mut near: Vec<(usize, f32)> = moods
        .iter()
        .enumerate()
        .map(|(i, m)| (i, (query.iter().zip(m).map(|(a, b)| a * b).sum::<f32>() - floor) / (1.0 - floor)))
        .filter(|m| m.1 > 0.0)
        .collect();
    near.sort_by(|a, b| b.1.total_cmp(&a.1));
    near.truncate(MAX_MOODS);
    near
}

/// What one of a query's moods adds to a photo, from how far the photo stands out for it by look and by words.
pub fn mood_score(strength: f32, z_look: f32, z_words: f32, gate: f32) -> f32 {
    strength * (z_look - 1.0).max(0.0).hypot((z_words - 1.0).max(0.0) * gate).min(CAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_reads_as_its_closest_three_moods() {
        let axis = |i: usize| {
            let mut v = vec![0.0; 5];
            v[i] = 1.0;
            v
        };
        let moods: Vec<Vec<f32>> = (0..4).map(axis).collect();
        let got = read_moods(&[0.7, 0.5, 0.45, 0.43, 0.0], &moods, 0.42);
        assert_eq!(got.iter().map(|m| m.0).collect::<Vec<_>>(), [0, 1, 2]);
        assert!((got[0].1 - 0.28 / 0.58).abs() < 1e-5);
        assert!(read_moods(&[0.3, 0.2, 0.1, 0.0, 0.9], &moods, 0.42).is_empty());
    }

    #[test]
    fn mood_needs_to_stand_out_and_is_capped() {
        assert_eq!(mood_score(1.0, 0.9, 0.9, 1.0), 0.0);
        assert_eq!(mood_score(1.0, 1.0, 3.0, 0.0), 0.0);
        assert!((mood_score(0.5, 4.0, 5.0, 1.0) - 0.5 * 4.0).abs() < 1e-5);
    }

    #[test]
    fn mood_vectors_are_read_once_and_kept() {
        use crate::embed::{FakeImageEmbedder, FakeTextEmbedder};
        let store = Store::open_in_memory().unwrap();
        let (text, image) = (FakeTextEmbedder { dim: 16 }, FakeImageEmbedder { dim: 16 });
        let first = MoodVectors::load(&store, &text, &image).unwrap();
        assert_eq!((first.look.len(), first.words.len()), (MOODS.len(), MOODS.len()));
        assert_eq!(store.phrase_vectors(TextEmbedder::model_id(&text)).unwrap().len(), MOODS.len());
        assert_eq!(MoodVectors::load(&store, &text, &image).unwrap(), first);
    }
}
