//! Themes: the scenes and moods that recur in a library ("Golden hour", "Cozy moments", "Dogs"), found by
//! matching every photo's image vector against a hand-written vocabulary read by the same model's text tower.
//! A photo joins a theme only when the match clearly stands out, both for that phrase within this library and
//! against all matches at all; a theme needs enough photos to be one. Better a theme missing than a wrong one.

use rayon::prelude::*;

/// A theme the vocabulary can name: what the user sees, and what the model reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phrase {
    pub title: &'static str,
    pub prompt: &'static str,
}

const fn p(title: &'static str, prompt: &'static str) -> Phrase {
    Phrase { title, prompt }
}

/// Every theme Opal can find. Titles must be ones a person is glad to see over a group of their own photos:
/// warm and specific, never a category ("Outdoor", "Object").
pub const VOCABULARY: &[Phrase] = &[
    // Light
    p("Golden hour", "a photo taken at golden hour with warm, low sunlight"),
    p("Blue hour", "a photo taken at blue hour under a deep blue twilight sky"),
    p("Sunsets", "a photo of a colorful sunset sky"),
    p("Sunrises", "a photo of a sunrise at dawn"),
    p("City lights", "a photo of city lights at night"),
    p("Neon nights", "a photo of glowing neon signs at night"),
    p("Candlelight", "a photo lit by warm candlelight"),
    p("Silhouettes", "a photo of a dark silhouette against a bright sky"),
    p("Light and shadow", "a photo of strong sunlight casting long, graphic shadows"),
    p("Starry skies", "a photo of a starry night sky"),
    p("Northern lights", "a photo of the northern lights, a green aurora in the night sky"),
    p("Fireworks", "a photo of fireworks exploding in the night sky"),
    // Weather and seasons
    p("Rainy days", "a photo of a rainy day with raindrops and wet streets"),
    p("Snowy days", "a photo of a snowy day with everything covered in snow"),
    p("Foggy mornings", "a photo of a misty, foggy morning"),
    p("Stormy skies", "a photo of dramatic, dark storm clouds"),
    p("Autumn colors", "a photo of autumn leaves in orange and red"),
    p("Spring blossoms", "a photo of cherry blossoms and spring flowers on trees"),
    p("Summer days", "a photo of a bright, hot summer day"),
    p("Rainbows", "a photo of a rainbow in the sky"),
    p("Blue skies", "a photo of a clear blue sky with white clouds"),
    // Places and scenes
    p("Beach days", "a photo of a sandy beach by the sea"),
    p("Ocean waves", "a photo of ocean waves crashing"),
    p("Still waters", "a photo of a calm lake with mirror-like reflections"),
    p("Waterfalls", "a photo of a waterfall"),
    p("Rivers", "a photo of a river winding through the landscape"),
    p("Mountain views", "a photo of a mountain landscape with high peaks"),
    p("Forest walks", "a photo of a path through a green forest"),
    p("Deserts", "a photo of a desert landscape with sand dunes"),
    p("Fields and meadows", "a photo of open fields and meadows in the countryside"),
    p("Gardens", "a photo of a lush, well-kept garden"),
    p("City streets", "a photo of a busy city street"),
    p("Skylines", "a photo of a city skyline with tall buildings"),
    p("Architecture", "a photo of striking architecture and building facades"),
    p("Old towns", "a photo of historic old town streets with old buildings"),
    p("Bridges", "a photo of a bridge"),
    p("Train journeys", "a photo of a train, a railway station or a view from a train window"),
    p("Above the clouds", "a photo taken from an airplane window above the clouds"),
    p("Road trips", "a photo of an open road on a road trip"),
    p("Camping", "a photo of a tent at a campsite in nature"),
    p("Cozy cafés", "a photo inside a cozy café"),
    p("Bookshops and libraries", "a photo of shelves full of books in a bookshop or library"),
    p("Museums and galleries", "a photo inside a museum or an art gallery"),
    p("Markets", "a photo of a busy street market with stalls"),
    p("At home", "a photo of a cozy living room at home"),
    p("Window views", "a photo looking out through a window"),
    p("Rooftops", "a photo of a view over the rooftops of a city"),
    p("Harbors and boats", "a photo of boats moored in a harbor"),
    p("Parks", "a photo of people relaxing in a green city park"),
    p("Snowy peaks", "a photo of snow-capped mountain peaks"),
    p("Islands", "a photo of a tropical island with palm trees and turquoise water"),
    p("Churches and temples", "a photo of a church, cathedral or temple"),
    p("Castles", "a photo of a castle"),
    p("Lighthouses", "a photo of a lighthouse on the coast"),
    p("Street art", "a photo of a colorful mural or graffiti on a wall"),
    // Moments and activities
    p("Celebrations", "a photo of people celebrating at a party"),
    p("Birthdays", "a photo of a birthday cake with lit candles"),
    p("Weddings", "a photo of a wedding with a bride and groom"),
    p("Live music", "a photo of a band playing live music at a concert"),
    p("Festivals", "a photo of a crowded outdoor festival"),
    p("Dinners with friends", "a photo of friends sharing a meal around a table"),
    p("Family time", "a photo of a family spending time together"),
    p("Kids at play", "a photo of children playing"),
    p("Little ones", "a photo of a baby"),
    p("Selfies", "a selfie photo of a smiling face taken at arm's length"),
    p("Group photos", "a photo of a group of friends posing together"),
    p("Hiking", "a photo of people hiking on a mountain trail"),
    p("On two wheels", "a photo of someone riding a bicycle"),
    p("Swimming", "a photo of people swimming in a pool or the sea"),
    p("Ski days", "a photo of skiing or snowboarding on a snowy slope"),
    p("Surfing", "a photo of a surfer riding a wave"),
    p("Game day", "a photo of a sports match in a stadium"),
    p("Workouts", "a photo of someone working out at the gym"),
    p("Yoga", "a photo of someone doing yoga"),
    p("Reading time", "a photo of a person reading a book"),
    p("Desk setups", "a photo of a desk with a laptop and a workspace"),
    p("Making music", "a photo of someone playing a musical instrument"),
    p("Art and making", "a photo of paintings, drawings and art supplies"),
    p("Gardening", "a photo of someone gardening and planting"),
    p("Cooking at home", "a photo of someone cooking in a home kitchen"),
    p("Baking", "a photo of baking with dough, flour and a rolling pin"),
    p("Picnics", "a photo of a picnic on a blanket in the grass"),
    p("Christmas", "a photo of Christmas with a decorated tree and lights"),
    p("Halloween", "a photo of Halloween with carved pumpkins and costumes"),
    p("Graduation", "a photo of a graduation ceremony with caps and gowns"),
    p("Dancing", "a photo of people dancing"),
    p("Nights out", "a photo of friends having drinks at a bar at night"),
    p("Slow mornings", "a photo of a slow, quiet morning with coffee in soft light"),
    p("Fishing", "a photo of someone fishing"),
    p("Sailing", "a photo of a sailboat on the water"),
    // Food and drink
    p("Coffee moments", "a photo of a cup of coffee"),
    p("Tea time", "a photo of a cup of tea and a teapot"),
    p("Breakfast", "a photo of breakfast with eggs, toast and fruit"),
    p("Pizza night", "a photo of a pizza"),
    p("Sushi", "a photo of sushi"),
    p("Pasta", "a photo of a plate of pasta"),
    p("Burgers", "a photo of a burger and fries"),
    p("Sweet treats", "a photo of desserts, cakes and sweets"),
    p("Ice cream", "a photo of an ice cream cone"),
    p("Street food", "a photo of street food from a food stall"),
    p("Fine dining", "a photo of an elegant plated dish at a fine restaurant"),
    p("Fresh fruit", "a photo of fresh, colorful fruit"),
    p("Cocktails", "a photo of a cocktail in a glass"),
    p("Wine", "a photo of glasses of wine"),
    p("Beer", "a photo of a glass of beer"),
    p("Fresh bread", "a photo of bread and pastries from a bakery"),
    p("Barbecue", "a photo of food grilling on a barbecue"),
    // Animals
    p("Dogs", "a photo of a dog"),
    p("Cats", "a photo of a cat"),
    p("Birds", "a photo of a bird"),
    p("Horses", "a photo of a horse"),
    p("Wildlife", "a photo of wild animals in nature"),
    p("Farm animals", "a photo of cows, sheep or goats on a farm"),
    p("Under the sea", "a photo of fish and sea life underwater"),
    p("Little creatures", "a photo of a butterfly or a small insect up close"),
    // Moods
    p("Cozy moments", "a cozy, warm and comfortable scene"),
    p("Calm and quiet", "a calm, peaceful and quiet scene"),
    p("Pure joy", "a photo of people laughing, full of joy"),
    p("Moody", "a moody, melancholic scene with muted colors"),
    p("Love", "a photo of a romantic moment between a couple"),
    p("Nostalgia", "a nostalgic photo with a faded, vintage look"),
    p("Adventure", "a photo of an adventurous journey through wild landscapes"),
    p("Solitude", "a photo of a lone person in a vast, empty landscape"),
    p("Playful", "a playful, fun and silly scene"),
    p("Dreamy", "a dreamy, soft and hazy scene"),
    p("Awe", "a photo of an awe-inspiring view that feels enormous"),
    // Style and subject
    p("Black and white", "a black and white photo"),
    p("Minimal", "a minimalist photo with lots of empty space"),
    p("Bursts of color", "a vividly colorful photo full of bright colors"),
    p("Pastels", "a photo in soft pastel colors"),
    p("Reflections", "a photo of reflections in water, glass or a mirror"),
    p("Symmetry", "a perfectly symmetrical photo"),
    p("Up close", "a macro close-up photo of tiny details"),
    p("Portraits", "a portrait photo of a person's face"),
    p("Street life", "a candid street photo of strangers going about their day"),
    p("Patterns and textures", "a photo of repeating patterns and textures"),
    p("Flowers", "a close-up photo of flowers"),
    p("Green leaves", "a photo of houseplants and green leaves"),
    p("Trees", "a photo of a single big tree"),
    p("Cars", "a photo of a car"),
    p("Books", "a photo of books"),
    p("Handwritten", "a photo of handwritten notes or a letter"),
    p("Words to remember", "a photo of a printed quote or a page of text"),
    p("Signs", "a photo of a street sign or a shop sign"),
    p("Receipts and documents", "a photo of a receipt or a paper document"),
];

/// How sure a match must be. See [`discover`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Robust standard deviations (MAD) above the phrase's median over this library.
    pub z: f32,
    /// Robust standard deviations above the median of every photo–phrase match (nearly all non-matches).
    pub floor_sigmas: f32,
    /// A photo joins at most this many themes: its strongest.
    pub top_k: usize,
    /// Fewest photos a theme may have (larger libraries need one in 400).
    pub min_theme: usize,
    pub max_themes: usize,
    /// Themes sharing at least this share of photos (Jaccard) are one theme: the stronger stays.
    pub merge_jaccard: f32,
}

pub const PARAMS: Params = Params { z: 1.5, floor_sigmas: 3.0, top_k: 3, min_theme: 6, max_themes: 40, merge_jaccard: 0.5 };

/// A theme found in a library.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub title: String,
    /// `(photo index, z)`, best match first.
    pub members: Vec<(usize, f32)>,
    /// Size times mean z: how much of a theme it is.
    pub score: f32,
}

/// The themes among `photos` (L2-normalized image vectors) for `phrases` (L2-normalized text vectors of the
/// same model, titled by `titles`), strongest first.
pub fn discover(photos: &[Vec<f32>], phrases: &[Vec<f32>], titles: &[&str], params: &Params) -> Vec<Theme> {
    let (n, m) = (photos.len(), phrases.len());
    if n == 0 || m == 0 {
        return Vec::new();
    }
    // c[i * m + p]: how well photo i matches phrase p.
    let c: Vec<f32> = photos.par_iter().flat_map_iter(|v| phrases.iter().map(move |t| v.iter().zip(t).map(|(a, b)| a * b).sum::<f32>())).collect();
    // Center and spread of the non-matches: median and MAD, which the matches themselves cannot drag along
    // (a library that is half dogs still finds its dogs).
    let (all_center, all_spread) = center_spread(c.clone());
    if all_spread < FLAT {
        return Vec::new(); // every match the same: nothing stands out
    }
    let floor = all_center + params.floor_sigmas * all_spread;
    let per_phrase: Vec<(f32, f32)> = (0..m).into_par_iter().map(|p| center_spread((0..n).map(|i| c[i * m + p]).collect())).collect();
    let z = |i: usize, p: usize| {
        let (center, spread) = per_phrase[p];
        if spread < FLAT { f32::NEG_INFINITY } else { (c[i * m + p] - center) / spread }
    };
    let mut members: Vec<Vec<(usize, f32)>> = vec![Vec::new(); m];
    let mut best: Vec<(usize, f32)> = Vec::with_capacity(m);
    for i in 0..n {
        best.clear();
        best.extend((0..m).map(|p| (p, z(i, p))));
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        for &(p, zp) in best.iter().take(params.top_k) {
            if zp >= params.z && c[i * m + p] >= floor {
                members[p].push((i, zp));
            }
        }
    }
    let min = params.min_theme.max(n / 400);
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

    fn titles(ts: &[Theme]) -> Vec<&str> {
        ts.iter().map(|t| t.title.as_str()).collect()
    }

    #[test]
    fn a_clear_group_becomes_a_theme() {
        let mut seed = 1;
        let mut photos = near(&axis(0), 10, &mut seed);
        photos.extend(background(30, &mut seed));
        let found = discover(&photos, &[axis(0), axis(1)], &["Beach days", "Snowy days"], &PARAMS);
        assert_eq!(titles(&found), ["Beach days"]);
        let mut members: Vec<usize> = found[0].members.iter().map(|m| m.0).collect();
        members.sort();
        assert_eq!(members, (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn a_phrase_nothing_matches_makes_no_theme() {
        let mut seed = 2;
        let photos = background(40, &mut seed);
        assert!(discover(&photos, &[axis(0), axis(1)], &["Beach days", "Snowy days"], &PARAMS).is_empty());
    }

    #[test]
    fn too_few_members_is_no_theme() {
        let mut seed = 3;
        let mut photos = near(&axis(0), 3, &mut seed);
        photos.extend(background(30, &mut seed));
        assert!(discover(&photos, &[axis(0)], &["Beach days"], &PARAMS).is_empty());
    }

    #[test]
    fn identical_vectors_do_not_make_nan_themes() {
        let photos = vec![axis(0); 20];
        assert!(discover(&photos, &[axis(0), axis(1)], &["Beach days", "Snowy days"], &PARAMS).is_empty());
    }

    #[test]
    fn overlapping_themes_merge_into_the_stronger() {
        let mut seed = 5;
        let mut photos = near(&axis(0), 10, &mut seed);
        photos.extend(background(30, &mut seed));
        let twin = unit(axis(0).iter().zip(axis(1)).map(|(a, b)| a + 0.05 * b).collect());
        let found = discover(&photos, &[axis(0), twin], &["Beach days", "Seaside"], &PARAMS);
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
            let found = discover(&photos, &phrases, &["A", "B", "C", "D", "E"], &Params { top_k, ..PARAMS });
            found.iter().filter(|t| t.members.iter().any(|m| m.0 == everywhere)).count()
        };
        assert!(joined(5) > 3, "control: it does match all five");
        assert!(joined(PARAMS.top_k) <= PARAMS.top_k);
    }

    #[test]
    fn vocabulary_titles_are_unique_and_prompts_nonempty() {
        assert!(VOCABULARY.len() >= 100, "a vocabulary rich enough to find a library's themes");
        let mut seen = std::collections::HashSet::new();
        for p in VOCABULARY {
            assert!(seen.insert(p.title.to_lowercase()), "{} twice", p.title);
            assert!(!p.prompt.trim().is_empty() && p.prompt.starts_with("a "), "{}: {}", p.title, p.prompt);
        }
    }
}
