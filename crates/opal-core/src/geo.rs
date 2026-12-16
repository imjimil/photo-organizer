//! Offline places: GPS to "Paris, France" and place names to filters, from the GeoNames cities of 15,000+
//! people (CC BY 4.0, geonames.org) bundled in `data/`. Nothing leaves the machine.
use std::collections::HashMap;
use std::sync::OnceLock;

const PLACES: &str = include_str!("../data/places.tsv");
const COUNTRIES: &str = include_str!("../data/countries.tsv");
/// Within this distance the most populous city wins, so a photo at the Eiffel Tower reads "Paris", not a suburb.
const METRO_KM: f64 = 25.0;
/// Beyond this from any city a point is nowhere in particular (open sea, wilderness).
const MAX_KM: f64 = 100.0;

struct City {
    name: &'static str,
    ascii: &'static str,
    cc: &'static str,
    lat: f64,
    lon: f64,
    pop: u64,
}

struct Index {
    cities: Vec<City>,
    /// City indexes by 1° cell (floor of latitude, floor of longitude).
    grid: HashMap<(i32, i32), Vec<usize>>,
    countries: HashMap<&'static str, &'static str>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let cities: Vec<City> = PLACES
            .lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some(City { name: f.next()?, ascii: f.next()?, cc: f.next()?, lat: f.next()?.parse().ok()?, lon: f.next()?.parse().ok()?, pop: f.next()?.parse().ok()? })
            })
            .collect();
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, c) in cities.iter().enumerate() {
            grid.entry((c.lat.floor() as i32, c.lon.floor() as i32)).or_default().push(i);
        }
        let countries = COUNTRIES.lines().filter_map(|l| l.split_once('\t')).collect();
        Index { cities, grid, countries }
    })
}

pub(crate) fn km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let (dp, dl) = ((lat2 - lat1).to_radians(), (lon2 - lon1).to_radians());
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    6371.0 * 2.0 * a.sqrt().asin()
}

/// Where a photo was taken, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub city: &'static str,
    pub country: &'static str,
    /// ISO 3166 country code.
    pub cc: &'static str,
}

pub fn country_name(cc: &str) -> Option<&'static str> {
    index().countries.get(cc).copied()
}

/// The place a point is in: the most populous city within 25 km, else the nearest within 100 km.
pub fn nearest(lat: f64, lon: f64) -> Option<Place> {
    let idx = index();
    let (cy, cx) = (lat.floor() as i32, lon.floor() as i32);
    // A degree of longitude shrinks toward the poles: look wider east-west there.
    let span = (1.0 / lat.to_radians().cos().max(0.2)).ceil() as i32 + 1;
    let (mut big, mut close): (Option<&City>, Option<(f64, &City)>) = (None, None);
    for dy in -1..=1 {
        for dx in -span..=span {
            let x = (cx + dx + 180).rem_euclid(360) - 180;
            for &i in idx.grid.get(&(cy + dy, x)).into_iter().flatten() {
                let c = &idx.cities[i];
                let d = km(lat, lon, c.lat, c.lon);
                if d <= METRO_KM && big.is_none_or(|b| c.pop > b.pop) {
                    big = Some(c);
                }
                if d <= MAX_KM && close.is_none_or(|(bd, _)| d < bd) {
                    close = Some((d, c));
                }
            }
        }
    }
    let c = big.or(close.map(|c| c.1))?;
    Some(Place { city: c.name, country: country_name(c.cc).unwrap_or(c.cc), cc: c.cc })
}

/// A place named in a search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlaceQuery {
    City { name: &'static str, cc: &'static str, pop: u64 },
    Country { name: &'static str, cc: &'static str },
}

/// Common names GeoNames spells otherwise.
const ALIASES: [(&str, &str); 8] =
    [("usa", "US"), ("us", "US"), ("america", "US"), ("uk", "GB"), ("britain", "GB"), ("great britain", "GB"), ("england", "GB"), ("holland", "NL")];

fn bare(s: &str) -> String {
    s.trim().to_lowercase().trim_start_matches("the ").to_string() // "The Netherlands"
}

/// A country by common name, GeoNames name or (when `codes`) ISO code.
fn country_code(q: &str, codes: bool) -> Option<&'static str> {
    let idx = index();
    ALIASES
        .iter()
        .find(|a| a.0 == q)
        .and_then(|a| idx.countries.get_key_value(a.1).map(|(cc, _)| *cc))
        .or_else(|| idx.countries.iter().find(|(_, n)| bare(n) == q).map(|(cc, _)| *cc))
        .or_else(|| codes.then(|| idx.countries.keys().find(|k| k.eq_ignore_ascii_case(q)).copied()).flatten())
}

/// The most populous city called `q` (or "`q` City"), in country `cc` if given.
fn city_named(q: &str, cc: Option<&str>) -> Option<PlaceQuery> {
    let city_q = format!("{q} city");
    index()
        .cities
        .iter()
        .filter(|c| cc.is_none_or(|cc| c.cc == cc))
        .filter(|c| [c.name.to_lowercase(), c.ascii.to_lowercase()].iter().any(|n| *n == q || *n == city_q))
        .max_by_key(|c| c.pop)
        .map(|c| PlaceQuery::City { name: c.name, cc: c.cc, pop: c.pop })
}

/// The country or city called `name` (case-insensitive; the most populous city of that name). "Paris, US" or
/// "Paris, United States" picks the city in that country.
pub fn find(name: &str) -> Option<PlaceQuery> {
    let q = bare(name);
    if q.is_empty() {
        return None;
    }
    if let Some((city, country)) = q.rsplit_once(',') {
        return city_named(&bare(city), Some(country_code(&bare(country), true)?));
    }
    if let Some(cc) = country_code(&q, false) {
        return Some(PlaceQuery::Country { name: country_name(cc)?, cc });
    }
    city_named(&q, None)
}

/// Photos in one city: how many, where (the mean of their positions) and one to show.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct CityPhotos {
    pub city: String,
    pub count: usize,
    pub lat: f64,
    pub lon: f64,
    /// Image id of the photo there added most recently.
    pub cover: i64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct CountryPhotos {
    pub country: String,
    pub cc: String,
    pub count: usize,
    /// Most photos first.
    pub cities: Vec<CityPhotos>,
}

/// The library's geotagged photos by country and city, most photos first. Photos far from any city are left out.
pub fn places(store: &crate::store::Store) -> crate::error::Result<Vec<CountryPhotos>> {
    let mut by_city: HashMap<(&'static str, &'static str), (usize, f64, f64, i64)> = HashMap::new();
    for m in store.timeline()? {
        let Some((lat, lon)) = m.at else { continue };
        let id = m.id;
        if let Some(p) = nearest(lat, lon) {
            let e = by_city.entry((p.cc, p.city)).or_insert((0, 0.0, 0.0, id.0));
            *e = (e.0 + 1, e.1 + lat, e.2 + lon, e.3.max(id.0));
        }
    }
    let mut countries: HashMap<&'static str, Vec<CityPhotos>> = HashMap::new();
    for ((cc, city), (n, lat, lon, cover)) in by_city {
        countries.entry(cc).or_default().push(CityPhotos { city: city.into(), count: n, lat: lat / n as f64, lon: lon / n as f64, cover });
    }
    let mut out: Vec<CountryPhotos> = countries
        .into_iter()
        .map(|(cc, mut cities)| {
            cities.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.city.cmp(&b.city)));
            CountryPhotos { country: country_name(cc).unwrap_or(cc).into(), cc: cc.into(), count: cities.iter().map(|c| c.count).sum(), cities }
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.country.cmp(&b.country)));
    Ok(out)
}

/// A city to set as a photo's place.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Spot {
    pub city: &'static str,
    pub country: &'static str,
    pub lat: f64,
    pub lon: f64,
}

/// Cities whose name starts with what was typed (accents optional), most populous first.
pub fn search(q: &str, limit: usize) -> Vec<Spot> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<&City> = index().cities.iter().filter(|c| c.name.to_lowercase().starts_with(&q) || c.ascii.to_lowercase().starts_with(&q)).collect();
    hits.sort_by_key(|c| std::cmp::Reverse(c.pop));
    hits.into_iter().take(limit).map(|c| Spot { city: c.name, country: country_name(c.cc).unwrap_or(c.cc), lat: c.lat, lon: c.lon }).collect()
}
