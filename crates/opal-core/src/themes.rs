//! Themes: the scenes, moods and subjects that recur in a library ("Golden hour", "Dogs", "Love", "Grief and
//! healing"), found by matching every photo against a hand-written vocabulary in two readings: how the photo
//! looks (its image vector against each phrase's look, read by the image model's text tower) and what the words
//! in it mean (its text vector against each phrase's meaning, read by the text model). A photo joins a theme only
//! when the match clearly stands out, both for that phrase within this library and against all matches at all;
//! a theme needs enough photos to be one. Better a theme missing than a wrong one.

use rayon::prelude::*;

/// A theme the vocabulary can name: the title the user sees, and what each reading compares against. A phrase
/// with no `look` is never read in the pictures, one with no `meaning` never in the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Phrase {
    pub title: &'static str,
    /// For the image model: what a photo of it looks like ("a photo of …").
    pub look: Option<&'static str>,
    /// For the text model, as a search query: what words about it say.
    pub meaning: Option<&'static str>,
    /// Other ways words speak of it, each read on its own: "I miss you" is about grief and never says so.
    pub also: &'static [&'static str],
}

impl Phrase {
    const fn also(self, also: &'static [&'static str]) -> Phrase {
        Phrase { also, ..self }
    }
}

const fn look(title: &'static str, look: &'static str) -> Phrase {
    Phrase { title, look: Some(look), meaning: None, also: &[] }
}

const fn meaning(title: &'static str, meaning: &'static str) -> Phrase {
    Phrase { title, look: None, meaning: Some(meaning), also: &[] }
}

const fn both(title: &'static str, look: &'static str, meaning: &'static str) -> Phrase {
    Phrase { title, look: Some(look), meaning: Some(meaning), also: &[] }
}

/// Every theme Opal can find. Titles must be ones a person is glad to see over a group of their own photos:
/// warm and specific, never a category ("Outdoor", "Object").
pub const VOCABULARY: &[Phrase] = &[
    // Light
    look("Golden hour", "a photo taken at golden hour with warm, low sunlight"),
    look("Blue hour", "a photo taken at blue hour under a deep blue twilight sky"),
    look("Sunrise and sunset", "a photo of the sun low on the horizon at sunrise or sunset"),
    look("City lights", "a photo of city lights at night"),
    look("Neon nights", "a photo of glowing neon signs at night"),
    look("Candlelight", "a photo lit by warm candlelight"),
    look("Silhouettes", "a photo of a dark silhouette against a bright sky"),
    look("Light and shadow", "a photo of strong sunlight casting long, graphic shadows"),
    look("Starry skies", "a photo of a starry night sky"),
    look("Northern lights", "a photo of the northern lights, a green aurora in the night sky"),
    look("Fireworks", "a photo of fireworks exploding in the night sky"),
    // Weather and seasons
    look("Rainy days", "a photo of a rainy day with raindrops and wet streets"),
    look("Snowy days", "a photo of a snowy day with everything covered in snow"),
    look("Foggy mornings", "a photo of a misty, foggy morning"),
    look("Stormy skies", "a photo of dramatic, dark storm clouds"),
    look("Autumn colors", "a photo of autumn leaves in orange and red"),
    look("Spring blossoms", "a photo of cherry blossoms and spring flowers on trees"),
    look("Summer days", "a photo of a bright, hot summer day"),
    look("Rainbows", "a photo of a rainbow in the sky"),
    look("Blue skies", "a photo of a clear blue sky with white clouds"),
    // Places and scenes
    look("Beach days", "a photo of a sandy beach by the sea"),
    look("Ocean waves", "a photo of ocean waves crashing"),
    look("Still waters", "a photo of a calm lake with mirror-like reflections"),
    look("Waterfalls", "a photo of a waterfall"),
    look("Rivers", "a photo of a river winding through the landscape"),
    look("Mountain views", "a photo of a mountain landscape with high peaks"),
    look("Forest walks", "a photo of a path through a green forest"),
    look("Deserts", "a photo of a desert landscape with sand dunes"),
    look("Fields and meadows", "a photo of open fields and meadows in the countryside"),
    look("Gardens", "a photo of a lush, well-kept garden"),
    look("City streets", "a photo of a busy city street"),
    look("Skylines", "a photo of a city skyline with tall buildings"),
    look("Architecture", "a photo of striking architecture and building facades"),
    look("Old towns", "a photo of historic old town streets with old buildings"),
    look("Bridges", "a photo of a bridge"),
    look("Train journeys", "a photo of a train, a railway station or a view from a train window"),
    look("Above the clouds", "a photo taken from an airplane window above the clouds"),
    look("Road trips", "a photo of an open road on a road trip"),
    look("Camping", "a photo of a tent at a campsite in nature"),
    look("Cozy cafés", "a photo inside a cozy café"),
    look("Bookshops and libraries", "a photo of shelves full of books in a bookshop or library"),
    look("Museums and galleries", "a photo inside a museum or an art gallery"),
    look("Markets", "a photo of a busy street market with stalls"),
    look("At home", "a photo of a cozy living room at home"),
    look("Window views", "a photo looking out through a window"),
    look("Rooftops", "a photo of a view over the rooftops of a city"),
    look("Harbors and boats", "a photo of boats moored in a harbor"),
    look("Parks", "a photo of people relaxing in a green city park"),
    look("Snowy peaks", "a photo of snow-capped mountain peaks"),
    look("Islands", "a photo of a tropical island with palm trees and turquoise water"),
    look("Churches and temples", "a photo of a church, cathedral or temple"),
    look("Castles", "a photo of a castle"),
    look("Lighthouses", "a photo of a lighthouse on the coast"),
    look("Street art", "a photo of a colorful mural or graffiti on a wall"),
    // Moments and activities
    look("Celebrations", "a photo of people celebrating at a party"),
    look("Birthdays", "a photo of a birthday cake with lit candles"),
    look("Weddings", "a photo of a wedding with a bride and groom"),
    look("Live music", "a photo of a band playing live music at a concert"),
    look("Festivals", "a photo of a crowded outdoor festival"),
    look("Dinners with friends", "a photo of friends sharing a meal around a table"),
    both("Family time", "a photo of a family spending time together", "love for family, parents, children and siblings").also(&["my brother", "my mother"]),
    look("Kids at play", "a photo of children playing"),
    look("Little ones", "a photo of a baby"),
    look("Selfies", "a selfie photo of a smiling face taken at arm's length"),
    look("Group photos", "a photo of a group of friends posing together"),
    look("Hiking", "a photo of people hiking on a mountain trail"),
    look("On two wheels", "a photo of someone riding a bicycle"),
    look("Swimming", "a photo of people swimming in a pool or the sea"),
    look("Ski days", "a photo of skiing or snowboarding on a snowy slope"),
    look("Surfing", "a photo of a surfer riding a wave"),
    look("Game day", "a photo of a sports match in a stadium"),
    look("Workouts", "a photo of someone working out at the gym"),
    look("Yoga", "a photo of someone doing yoga"),
    look("Reading time", "a photo of a person reading a book"),
    look("Desk setups", "a photo of a desk with a laptop and a workspace"),
    look("Making music", "a photo of someone playing a musical instrument"),
    look("Art and making", "a photo of paintings, drawings and art supplies"),
    look("Gardening", "a photo of someone gardening and planting"),
    look("Cooking at home", "a photo of someone cooking in a home kitchen"),
    look("Baking", "a photo of baking with dough, flour and a rolling pin"),
    look("Picnics", "a photo of a picnic on a blanket in the grass"),
    look("Christmas", "a photo of Christmas with a decorated tree and lights"),
    look("Halloween", "a photo of Halloween with carved pumpkins and costumes"),
    look("Graduation", "a photo of a graduation ceremony with caps and gowns"),
    look("Dancing", "a photo of people dancing"),
    look("Nights out", "a photo of friends having drinks at a bar at night"),
    look("Slow mornings", "a photo of a slow, quiet morning with coffee in soft light"),
    look("Fishing", "a photo of someone fishing"),
    look("Sailing", "a photo of a sailboat on the water"),
    // Food and drink
    look("Coffee moments", "a photo of a cup of coffee"),
    look("Tea time", "a photo of a cup of tea and a teapot"),
    look("Breakfast", "a photo of breakfast with eggs, toast and fruit"),
    look("Pizza night", "a photo of a pizza"),
    look("Sushi", "a photo of sushi"),
    look("Pasta", "a photo of a plate of pasta"),
    look("Burgers", "a photo of a burger and fries"),
    look("Sweet treats", "a photo of desserts, cakes and sweets"),
    look("Ice cream", "a photo of an ice cream cone"),
    look("Street food", "a photo of street food from a food stall"),
    look("Fine dining", "a photo of an elegant plated dish at a fine restaurant"),
    look("Fresh fruit", "a photo of fresh, colorful fruit"),
    look("Cocktails", "a photo of a cocktail in a glass"),
    look("Wine", "a photo of glasses of wine"),
    look("Beer", "a photo of a glass of beer"),
    look("Fresh bread", "a photo of bread and pastries from a bakery"),
    look("Barbecue", "a photo of food grilling on a barbecue"),
    // Animals
    look("Dogs", "a photo of a dog"),
    look("Cats", "a photo of a cat"),
    look("Birds", "a photo of a bird"),
    look("Horses", "a photo of a horse"),
    look("Wildlife", "a photo of wild animals in nature"),
    look("Farm animals", "a photo of cows, sheep or goats on a farm"),
    look("Under the sea", "a photo of fish and sea life underwater"),
    look("Little creatures", "a photo of a butterfly or a small insect up close"),
    // Moods
    look("Cozy moments", "a cozy, warm and comfortable scene"),
    both("Calm and quiet", "a calm, peaceful and quiet scene", "calm, peace and quiet"),
    both("Pure joy", "a photo of people laughing, full of joy", "joy, happiness and laughter"),
    both("Melancholy", "a moody, melancholic scene with muted colors", "sadness and melancholy"),
    both("Love", "a photo of a romantic moment between a couple", "being in love and loving someone deeply"),
    both("Nostalgia", "a nostalgic photo with a faded, vintage look", "nostalgia and memories of the past"),
    look("Adventure", "a photo of an adventurous journey through wild landscapes"),
    both("Solitude", "a photo of a lone person in a vast, empty landscape", "peaceful solitude, enjoying time alone"),
    look("Playful", "a playful, fun and silly scene"),
    look("Dreamy", "a dreamy, soft and hazy scene"),
    both("Awe", "a photo of an awe-inspiring view that feels enormous", "awe and wonder at the world and the universe"),
    // Style and subject
    look("Black and white", "a black and white photo"),
    look("Minimal", "a minimalist photo with lots of empty space"),
    look("Bursts of color", "a vividly colorful photo full of bright colors"),
    look("Pastels", "a photo in soft pastel colors"),
    look("Reflections", "a photo of reflections in water, glass or a mirror"),
    look("Symmetry", "a perfectly symmetrical photo"),
    look("Up close", "a macro close-up photo of tiny details"),
    look("Portraits", "a portrait photo of a person's face"),
    look("Street life", "a candid street photo of strangers going about their day"),
    look("Patterns and textures", "a photo of repeating patterns and textures"),
    look("Flowers", "a close-up photo of flowers"),
    look("Green leaves", "a photo of houseplants and green leaves"),
    look("Trees", "a photo of a single big tree"),
    look("Cars", "a photo of a car"),
    look("Books", "a photo of books"),
    look("Handwritten", "a photo of handwritten notes or a letter"),
    look("Words to remember", "a photo of a printed quote or a page of text"),
    look("Signs", "a photo of a street sign or a shop sign"),
    look("Receipts and documents", "a photo of a receipt or a paper document"),
    // What the words say (quotes, notes, posts): read from the text in the image
    meaning("Grief and healing", "grief after losing someone, and slowly healing").also(&["mourning the death of a loved one", "missing someone who passed away", "learning to live with grief"]),
    meaning("Missing someone", "missing someone who is far away or gone").also(&["I miss you"]),
    meaning("Loneliness", "feeling lonely and alone, even around people"),
    meaning("Heartbreak", "heartbreak after a breakup"),
    meaning("Hope", "hope that things will get better"),
    meaning("Be gentle with yourself", "being gentle, soft and kind to yourself"),
    meaning("Friendship", "friendship and best friends"),
    meaning("Growing up", "growing up, childhood and getting older"),
    meaning("Finding home", "longing for home and a place to belong"),
    meaning("Faith", "faith, God and prayer").also(&["God", "prayer"]),
    meaning("Courage", "courage and being brave when afraid"),
    meaning("Letting go", "letting go, moving on and endings"),
    meaning("A busy mind", "anxiety and an overwhelmed, restless mind"),
    meaning("Gratitude", "gratitude and appreciating the small things"),
    meaning("New beginnings", "change, new beginnings and starting over"),
    meaning("On writing", "writing, poetry and the life of a writer"),
    meaning("Myths and legends", "Greek myths, gods and legends").also(&["Greek mythology", "Orpheus and Eurydice"]),
    meaning("From great writers", "a quote from a famous author, poet or philosopher"),
    meaning("Made me laugh", "a funny joke or something silly"),
    meaning("Life lessons", "advice about how to live a good life"),
    meaning("Dreams", "dreams and wishes for the future"),
    meaning("Running on empty", "exhaustion, burnout and being tired of everything"),
    meaning("Kindness", "being kind to other people"),
    meaning("Recipes", "a recipe with ingredients and cooking steps"),
];

/// Goes up when [`discover`] or how phrases are read changes: themes found by older rules are found again.
pub const RULES: u32 = 2;

/// How sure a match must be. See [`discover`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Robust standard deviations (MAD) above the phrase's median over this library.
    pub z: f32,
    /// A photo joins at most this many themes: its strongest.
    pub top_k: usize,
    /// Fewest photos a theme may have (larger libraries need one in 400).
    pub min_theme: usize,
    pub max_themes: usize,
    /// Themes sharing at least this share of photos (Jaccard) are one theme: the stronger stays.
    pub merge_jaccard: f32,
}

pub const PARAMS: Params = Params { z: 1.5, top_k: 3, min_theme: 6, max_themes: 40, merge_jaccard: 0.5 };

/// The floor of the pictures' reading, in robust standard deviations: at 2, a rain-on-a-leaf photo joined
/// "Rainy days" and a gas pump "Cars" on 400 Unsplash photos; at 3, every member of every theme was right.
pub const LOOK_FLOOR: f32 = 3.0;
/// The floor of the words' reading. Text about anything is closer to text about anything else than pictures
/// are to pictures, so all matches crowd together and 3 left a library of 241 quotes with one theme.
pub const MEANING_FLOOR: f32 = 2.0;

/// A theme found in a library.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub title: String,
    /// `(photo index, z)`, best match first.
    pub members: Vec<(usize, f32)>,
    /// Size times mean z: how much of a theme it is.
    pub score: f32,
}

/// One reading of the library: the photos it can read, each scored against every phrase it has a form for.
/// Filled a page of vectors at a time, so a library's vectors are never in memory at once, only its scores.
pub struct Channel {
    /// Vocabulary index of each column, and the L2-normalized vector of one way to say that phrase here.
    phrases: Vec<(usize, Vec<f32>)>,
    /// Library index of each row.
    photos: Vec<usize>,
    /// Cosine similarity of row photo and column phrase, row-major.
    scores: Vec<f32>,
    floor_sigmas: f32,
}

impl Channel {
    /// A reading with no photos yet. `phrases` are vocabulary indices with an L2-normalized vector here, one for
    /// each way to say the phrase. A match must clear the median of every photo–phrase match (nearly all
    /// non-matches) by `floor_sigmas` robust standard deviations: [`LOOK_FLOOR`] or [`MEANING_FLOOR`].
    pub fn new(phrases: Vec<(usize, Vec<f32>)>, floor_sigmas: f32) -> Channel {
        Channel { phrases, photos: Vec::new(), scores: Vec::new(), floor_sigmas }
    }

    /// Scores `(library index, L2-normalized vector)` photos (not every photo has words to read).
    pub fn add(&mut self, page: &[(usize, Vec<f32>)]) {
        let phrases = &self.phrases;
        self.scores.par_extend(page.par_iter().flat_map_iter(|(_, v)| phrases.iter().map(move |(_, t)| v.iter().zip(t).map(|(a, b)| a * b).sum::<f32>())));
        self.photos.extend(page.iter().map(|(i, _)| *i));
    }
}

/// The themes among `photo_count` photos, read through `channels`, named by `titles` (vocabulary order),
/// strongest first. Each reading keeps its own statistics, so models with different score scales combine.
pub fn discover(channels: &[Channel], titles: &[&str], photo_count: usize, params: &Params) -> Vec<Theme> {
    // Per photo, its candidate themes: (phrase, z), the best z when both readings match.
    let mut candidates: Vec<Vec<(usize, f32)>> = vec![Vec::new(); photo_count];
    for ch in channels {
        for (i, p, z) in matches(ch, params) {
            match candidates[i].iter_mut().find(|c| c.0 == p) {
                Some(c) => c.1 = c.1.max(z),
                None => candidates[i].push((p, z)),
            }
        }
    }
    let mut members: Vec<Vec<(usize, f32)>> = vec![Vec::new(); titles.len()];
    for (i, mut cs) in candidates.into_iter().enumerate() {
        cs.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (p, z) in cs.into_iter().take(params.top_k) {
            members[p].push((i, z));
        }
    }
    let min = params.min_theme.max(photo_count / 400);
    let mut themes: Vec<Theme> = members
        .into_iter()
        .enumerate()
        .filter(|(_, ms)| ms.len() >= min)
        .map(|(p, mut ms)| {
            ms.sort_by(|a, b| b.1.total_cmp(&a.1));
            let mean_z = ms.iter().map(|m| m.1).sum::<f32>() / ms.len() as f32;
            Theme { title: titles[p].to_string(), score: ms.len() as f32 * mean_z, members: ms }
        })
        .collect();
    themes.sort_by(|a, b| b.score.total_cmp(&a.score));
    // Two phrases that found the same photos are one theme: the stronger names it.
    let mut kept: Vec<(Theme, std::collections::HashSet<usize>)> = Vec::new();
    for t in themes {
        let set: std::collections::HashSet<usize> = t.members.iter().map(|m| m.0).collect();
        let same = kept.iter().any(|(_, k)| k.intersection(&set).count() as f32 >= params.merge_jaccard * k.union(&set).count() as f32);
        if !same {
            kept.push((t, set));
        }
        if kept.len() == params.max_themes {
            break;
        }
    }
    kept.into_iter().map(|(t, _)| t).collect()
}

/// `(photo index, phrase, z)` for every match in one reading that clears both bars and is among the photo's
/// `top_k` there.
fn matches(ch: &Channel, params: &Params) -> Vec<(usize, usize, f32)> {
    let (n, m, c) = (ch.photos.len(), ch.phrases.len(), &ch.scores);
    if n == 0 || m == 0 {
        return Vec::new();
    }
    // Center and spread of the non-matches: median and MAD, which the matches themselves cannot drag along
    // (a library that is half dogs still finds its dogs).
    let (all_center, all_spread) = center_spread(c.clone());
    if all_spread < FLAT {
        return Vec::new(); // every match the same: nothing stands out
    }
    let floor = all_center + ch.floor_sigmas * all_spread;
    let per_phrase: Vec<(f32, f32)> = (0..m).into_par_iter().map(|k| center_spread((0..n).map(|i| c[i * m + k]).collect())).collect();
    let mut out = Vec::new();
    let mut zs: Vec<(usize, f32)> = Vec::with_capacity(m);
    for (i, photo) in ch.photos.iter().enumerate() {
        zs.clear();
        zs.extend((0..m).map(|k| {
            let (center, spread) = per_phrase[k];
            (k, if spread < FLAT { f32::NEG_INFINITY } else { (c[i * m + k] - center) / spread })
        }));
        zs.sort_by(|a, b| b.1.total_cmp(&a.1));
        // A phrase counts once, by the way of saying it that matches best.
        let mut seen: Vec<usize> = Vec::with_capacity(params.top_k);
        for &(k, z) in &zs {
            let phrase = ch.phrases[k].0;
            if z < params.z || seen.len() == params.top_k {
                break;
            }
            if seen.contains(&phrase) {
                continue;
            }
            seen.push(phrase);
            if c[i * m + k] >= floor {
                out.push((*photo, phrase, z));
            }
        }
    }
    out
}

/// Below this spread, values are all the same.
const FLAT: f32 = 1e-6;

/// Median, and the median absolute deviation scaled to a normal standard deviation (× 1.4826).
fn center_spread(mut values: Vec<f32>) -> (f32, f32) {
    let median = |v: &mut Vec<f32>| {
        let mid = v.len() / 2;
        *v.select_nth_unstable_by(mid, f32::total_cmp).1
    };
    let center = median(&mut values);
    let mut dev: Vec<f32> = values.iter().map(|v| (v - center).abs()).collect();
    (center, 1.4826 * median(&mut dev))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIM: usize = 8;

    fn unit(v: Vec<f32>) -> Vec<f32> {
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        v.into_iter().map(|x| x / n).collect()
    }

    /// Deterministic noise in [-1, 1).
    fn noise(seed: &mut u64) -> f32 {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((*seed >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
    }

    fn axis(i: usize) -> Vec<f32> {
        (0..DIM).map(|d| if d == i { 1.0 } else { 0.0 }).collect()
    }

    /// `n` photos close to `v` (cosine about 0.9).
    fn near(v: &[f32], n: usize, seed: &mut u64) -> Vec<Vec<f32>> {
        (0..n).map(|_| unit(v.iter().map(|x| x * 2.0 + 0.4 * noise(seed)).collect())).collect()
    }

    /// `n` photos spread over the last dimensions, away from the first two (where test phrases point).
    fn background(n: usize, seed: &mut u64) -> Vec<Vec<f32>> {
        (0..n).map(|_| unit((0..DIM).map(|d| if d < 2 { 0.05 * noise(seed) } else { noise(seed) }).collect())).collect()
    }

    /// One reading over `photos` (indices in order) with every phrase present.
    fn one(photos: &[Vec<f32>], phrases: &[Vec<f32>], titles: &[&str], params: &Params) -> Vec<Theme> {
        discover(&[reading(photos.iter().cloned().enumerate().collect(), &phrases.iter().cloned().map(Some).collect::<Vec<_>>(), LOOK_FLOOR)], titles, photos.len(), params)
    }

    fn reading(photos: Vec<(usize, Vec<f32>)>, phrases: &[Option<Vec<f32>>], floor_sigmas: f32) -> Channel {
        let mut ch = Channel::new(phrases.iter().cloned().enumerate().filter_map(|(p, v)| Some((p, v?))).collect(), floor_sigmas);
        ch.add(&photos);
        ch
    }

    fn titles(ts: &[Theme]) -> Vec<&str> {
        ts.iter().map(|t| t.title.as_str()).collect()
    }

    #[test]
    fn a_clear_group_becomes_a_theme() {
        let mut seed = 1;
        let mut photos = near(&axis(0), 10, &mut seed);
        photos.extend(background(30, &mut seed));
        let found = one(&photos, &[axis(0), axis(1)], &["Beach days", "Snowy days"], &PARAMS);
        assert_eq!(titles(&found), ["Beach days"]);
        let mut members: Vec<usize> = found[0].members.iter().map(|m| m.0).collect();
        members.sort();
        assert_eq!(members, (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn a_phrase_nothing_matches_makes_no_theme() {
        let mut seed = 2;
        let photos = background(40, &mut seed);
        assert!(one(&photos, &[axis(0), axis(1)], &["Beach days", "Snowy days"], &PARAMS).is_empty());
    }

    #[test]
    fn too_few_members_is_no_theme() {
        let mut seed = 3;
        let mut photos = near(&axis(0), 3, &mut seed);
        photos.extend(background(30, &mut seed));
        assert!(one(&photos, &[axis(0)], &["Beach days"], &PARAMS).is_empty());
    }

    #[test]
    fn identical_vectors_do_not_make_nan_themes() {
        let photos = vec![axis(0); 20];
        assert!(one(&photos, &[axis(0), axis(1)], &["Beach days", "Snowy days"], &PARAMS).is_empty());
    }

    #[test]
    fn overlapping_themes_merge_into_the_stronger() {
        let mut seed = 5;
        let mut photos = near(&axis(0), 10, &mut seed);
        photos.extend(background(30, &mut seed));
        let twin = unit(axis(0).iter().zip(axis(1)).map(|(a, b)| a + 0.05 * b).collect());
        let found = one(&photos, &[axis(0), twin], &["Beach days", "Seaside"], &PARAMS);
        assert_eq!(found.len(), 1, "{:?}", titles(&found));
    }

    #[test]
    fn a_photo_joins_at_most_top_k_themes() {
        let mut seed = 6;
        // Five groups along the first five axes, and one photo that matches all five phrases a little.
        let mut photos = Vec::new();
        for i in 0..5 {
            photos.extend(near(&axis(i), 8, &mut seed));
        }
        photos.extend((0..30).map(|_| unit((0..DIM).map(|d| if d < 5 { 0.05 * noise(&mut seed) } else { noise(&mut seed) }).collect())));
        let everywhere = photos.len();
        photos.push(unit((0..DIM).map(|d| if d < 5 { 1.0 } else { 0.0 }).collect()));
        let phrases: Vec<Vec<f32>> = (0..5).map(axis).collect();
        let joined = |top_k| {
            let found = one(&photos, &phrases, &["A", "B", "C", "D", "E"], &Params { top_k, ..PARAMS });
            found.iter().filter(|t| t.members.iter().any(|m| m.0 == everywhere)).count()
        };
        assert!(joined(5) > 3, "control: it does match all five");
        assert!(joined(PARAMS.top_k) <= PARAMS.top_k);
    }

    #[test]
    fn a_theme_found_in_both_readings_counts_each_photo_once() {
        let mut seed = 8;
        let mut pics = near(&axis(0), 8, &mut seed);
        pics.extend(background(30, &mut seed));
        let words = pics.clone();
        let pics: Vec<(usize, Vec<f32>)> = pics.into_iter().enumerate().collect();
        let words: Vec<(usize, Vec<f32>)> = words.into_iter().enumerate().collect();
        let phrases = vec![Some(axis(0))];
        let found = discover(&[reading(pics.clone(), &phrases, LOOK_FLOOR), reading(words.clone(), &phrases, MEANING_FLOOR)], &["Love"], 38, &PARAMS);
        assert_eq!(found[0].members.len(), 8);
    }

    #[test]
    fn each_reading_clears_its_own_floor() {
        let mut seed = 10;
        let mut photos = near(&axis(0), 8, &mut seed);
        photos.extend(background(40, &mut seed));
        let photos: Vec<(usize, Vec<f32>)> = photos.into_iter().enumerate().collect();
        let phrases = vec![Some(axis(0))];
        let at = |floor_sigmas| discover(&[reading(photos.clone(), &phrases, floor_sigmas)], &["Love"], 48, &PARAMS).len();
        assert_eq!((at(MEANING_FLOOR), at(1000.0)), (1, 0));
    }

    #[test]
    fn a_theme_can_come_from_the_words_alone() {
        let mut seed = 9;
        // Pictures say nothing; only photos 0..28 have words, and those of photos 20..28 say "Love".
        let pics: Vec<(usize, Vec<f32>)> = background(40, &mut seed).into_iter().enumerate().collect();
        let mut words: Vec<(usize, Vec<f32>)> = near(&axis(0), 8, &mut seed).into_iter().enumerate().map(|(i, v)| (i + 20, v)).collect();
        words.extend(background(20, &mut seed).into_iter().enumerate());
        let (no_look, meaning) = (vec![None], vec![Some(axis(0))]);
        let found = discover(&[reading(pics.clone(), &no_look, LOOK_FLOOR), reading(words.clone(), &meaning, MEANING_FLOOR)], &["Love"], 40, &PARAMS);
        assert_eq!(titles(&found), ["Love"]);
        let mut got: Vec<usize> = found[0].members.iter().map(|m| m.0).collect();
        got.sort();
        assert_eq!(got, (20..28).collect::<Vec<_>>(), "indices are the library's, not the reading's");
    }

    #[test]
    fn a_theme_gathers_every_way_of_saying_it_and_counts_a_photo_once() {
        let mut seed = 11;
        let mut photos = near(&axis(0), 6, &mut seed);
        photos.extend(near(&axis(1), 6, &mut seed));
        photos.push(unit(axis(0).iter().zip(axis(1)).map(|(a, b)| a + b).collect())); // says both
        photos.extend(background(40, &mut seed));
        let mut ch = Channel::new(vec![(0, axis(0)), (0, axis(1))], MEANING_FLOOR);
        ch.add(&photos.iter().cloned().enumerate().collect::<Vec<_>>());
        let found = discover(&[ch], &["Grief"], photos.len(), &PARAMS);
        let mut members: Vec<usize> = found[0].members.iter().map(|m| m.0).collect();
        members.sort();
        assert_eq!(members, (0..13).collect::<Vec<_>>());
    }

    #[test]
    fn vocabulary_titles_are_unique_and_prompts_nonempty() {
        assert!(VOCABULARY.len() >= 100, "a vocabulary rich enough to find a library's themes");
        let mut seen = std::collections::HashSet::new();
        for p in VOCABULARY {
            assert!(seen.insert(p.title.to_lowercase()), "{} twice", p.title);
            assert!(p.look.is_some() || p.meaning.is_some(), "{} is read nowhere", p.title);
            if let Some(look) = p.look {
                assert!(look.starts_with("a "), "{}: {look}", p.title);
            }
        }
    }
}
