//! Finds the library's themes (see [`crate::themes`]) from the vectors indexing left, and keeps them.
use crate::embed::{ImageTextEmbedder, TextEmbedder};
use crate::error::Result;
use crate::store::{Store, StoredTheme};
use crate::themes::{discover, Channel, Phrase, LOOK_FLOOR, MEANING_FLOOR, PARAMS, VOCABULARY};
use crate::types::{ContentHash, VecKind};

/// Vectors read per query: the walk holds one page of vectors, plus every photo's scores (~0.7 KB each).
const PAGE: usize = 2_000;

/// What the themes were found with: themes kept under another basis are not listed.
pub fn themes_basis(image_model: &str, text_model: &str) -> String {
    format!("{image_model}|{text_model}")
}

/// Finds the themes again and replaces the kept ones; the user's corrections stay. `look` and `meaning` are
/// asked only for phrases their model has not read before. Returns how many themes there are.
pub fn refresh_themes(store: &Store, look: &dyn ImageTextEmbedder, meaning: &dyn TextEmbedder) -> Result<usize> {
    let looks = phrases(store, look.model_id(), |p| p.look.into_iter().collect(), |t| look.embed_text(t))?;
    let meanings = phrases(store, meaning.model_id(), |p| p.meaning.iter().chain(p.also).copied().collect(), |t| meaning.embed_query(t))?;
    let mut library: Vec<ContentHash> = Vec::new();
    let mut index = std::collections::HashMap::new();
    let mut read = |kind: VecKind, model: &str, phrases: Vec<(usize, Vec<f32>)>, floor: f32| -> Result<Channel> {
        let mut ch = Channel::new(phrases, floor);
        let mut after = 0;
        loop {
            let page = store.vectors_after(kind, model, after, PAGE)?;
            let Some(last) = page.last() else { break };
            after = last.0;
            let rows: Vec<(usize, Vec<f32>)> = page
                .into_iter()
                .map(|(_, h, v)| {
                    let i = *index.entry(h.clone()).or_insert_with(|| {
                        library.push(h);
                        library.len() - 1
                    });
                    (i, v)
                })
                .collect();
            ch.add(&rows);
        }
        Ok(ch)
    };
    let channels = [read(VecKind::Image, look.model_id(), looks, LOOK_FLOOR)?, read(VecKind::TextQuote, meaning.model_id(), meanings, MEANING_FLOOR)?];
    let titles: Vec<&str> = VOCABULARY.iter().map(|p| p.title).collect();
    let themes: Vec<StoredTheme> = discover(&channels, &titles, library.len(), &PARAMS)
        .into_iter()
        .map(|t| StoredTheme { title: t.title, score: t.score, members: t.members.into_iter().map(|(i, z)| (library[i].clone(), z)).collect() })
        .collect();
    store.put_themes(&themes_basis(look.model_id(), meaning.model_id()), &themes)?;
    refresh_pets(store, look)?;
    super::bursts::refresh_bursts(store, look.model_id())?;
    Ok(themes.len())
}

/// Reads every photo for a dog or a cat ([`crate::pets`]) and replaces the stored answers.
pub fn refresh_pets(store: &Store, look: &dyn ImageTextEmbedder) -> Result<usize> {
    use crate::pets::{classify, MARGIN, PROMPTS};
    let mut cached = store.phrase_vectors(look.model_id())?;
    let missing: Vec<(&str, Vec<f32>)> = PROMPTS.iter().filter(|(t, _)| !cached.contains_key(*t)).map(|(t, _)| Ok((*t, look.embed_text(t)?))).collect::<Result<_>>()?;
    if !missing.is_empty() {
        store.put_phrase_vectors(look.model_id(), &missing)?;
        cached.extend(missing.into_iter().map(|(t, v)| (t.to_string(), v)));
    }
    let prompts: Vec<Vec<f32>> = PROMPTS.iter().map(|(t, _)| cached[*t].clone()).collect();
    let mut pets = Vec::new();
    let mut after = 0;
    loop {
        let page = store.vectors_after(VecKind::Image, look.model_id(), after, PAGE)?;
        let Some(last) = page.last() else { break };
        after = last.0;
        pets.extend(page.into_iter().filter_map(|(_, h, v)| classify(&v, &prompts, MARGIN).map(|p| (h, p))));
    }
    store.put_pets(&pets)?;
    Ok(pets.len())
}

/// The vectors of every vocabulary phrase's `forms` as `model` reads them, each with its phrase's index; `embed`
/// reads only those not cached yet.
fn phrases(store: &Store, model: &str, forms: fn(&Phrase) -> Vec<&'static str>, embed: impl Fn(&str) -> Result<Vec<f32>>) -> Result<Vec<(usize, Vec<f32>)>> {
    let mut cached = store.phrase_vectors(model)?;
    let missing: Vec<&str> = VOCABULARY.iter().flat_map(forms).filter(|t| !cached.contains_key(*t)).collect();
    if !missing.is_empty() {
        let read = missing.iter().map(|t| Ok((*t, embed(t)?))).collect::<Result<Vec<_>>>()?;
        store.put_phrase_vectors(model, &read)?;
        cached.extend(read.into_iter().map(|(t, v)| (t.to_string(), v)));
    }
    Ok(VOCABULARY.iter().enumerate().flat_map(|(i, p)| forms(p).into_iter().map(move |t| (i, t))).map(|(i, t)| (i, cached[t].clone())).collect())
}
