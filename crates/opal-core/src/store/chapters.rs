//! Years and Months: each month of the library with its best photos, for finding a time at a glance.
use std::collections::HashMap;

use super::{first, Flag, ImageRow, Store, View, VISIBLE, WHEN};
use crate::error::Result;
use crate::geo::nearest;
use crate::search::{is_kind, Kind};

#[derive(Clone, Debug)]
pub struct Chapter {
    /// `"2024-11"`, local time.
    pub month: String,
    pub count: usize,
    /// Best first: favorites, then the highest rated, then one from each day, busiest days first.
    pub covers: Vec<ImageRow>,
    /// The city most of the month's photos with a place were taken in.
    pub place: Option<String>,
}

/// More characters than this and a picture is mostly text: cropped to a cover, it can't be read.
const WORDY: usize = 80;

/// A photo that could be a month's cover.
struct Candidate {
    id: i64,
    day: String,
    score: i64,
}

/// A month while its photos are read.
struct Reading {
    month: String,
    count: usize,
    candidates: Vec<Candidate>,
    cities: HashMap<&'static str, usize>,
}

impl Store {
    /// The months of [`Store::months`], each with up to `covers` photos to show it by. Rejected photos never are
    /// one, and screenshots and pages of text only when there is nothing else.
    pub fn chapters(&self, view: &View, covers: usize) -> Result<Vec<Chapter>> {
        let (filter, src) = match view {
            View::All => (first(""), String::new()),
            View::Folder(id) => (format!("i.source_id = ?1 AND {}", first("AND j.source_id = i.source_id")), id.0.clone()),
            _ => return Ok(Vec::new()),
        };
        let mut months: Vec<Reading> = Vec::new();
        {
            let conn = self.conn();
            let sql = format!(
                "SELECT strftime('%Y-%m-%d', {WHEN}, 'unixepoch', 'localtime') AS d, i.id, i.rel_path,
                        f.content_hash IS NOT NULL, COALESCE(k.rating, 0), COALESCE(k.flag, 0), m.lat, m.lon, COALESCE(length(o.text), 0) > {WORDY}
                 FROM images i JOIN sources s ON s.id = i.source_id
                 LEFT JOIN marks k ON k.content_hash = i.content_hash
                 LEFT JOIN media m ON m.content_hash = i.content_hash
                 LEFT JOIN favorites f ON f.content_hash = i.content_hash
                 LEFT JOIN ocr o ON o.content_hash = i.content_hash
                 WHERE {VISIBLE} AND {filter} AND (?1 = ?1) ORDER BY d DESC, i.id"
            );
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query([&src])?;
            // Photos taken together share a city: look each spot (about a kilometer) up once.
            let mut cities: HashMap<(i64, i64), Option<&'static str>> = HashMap::new();
            while let Some(r) = rows.next()? {
                let day: String = r.get(0)?;
                if months.last().is_none_or(|m| m.month != day[..7]) {
                    months.push(Reading { month: day[..7].to_string(), count: 0, candidates: Vec::new(), cities: HashMap::new() });
                }
                let month = months.last_mut().unwrap();
                month.count += 1;
                if let (Some(lat), Some(lon)) = (r.get::<_, Option<f64>>(6)?, r.get::<_, Option<f64>>(7)?) {
                    let spot = ((lat * 100.0).round() as i64, (lon * 100.0).round() as i64);
                    if let Some(city) = *cities.entry(spot).or_insert_with(|| nearest(lat, lon).map(|p| p.city)) {
                        *month.cities.entry(city).or_default() += 1;
                    }
                }
                if Flag::from_i64(r.get(5)?) == Flag::Reject {
                    continue;
                }
                let (favorite, rating): (bool, i64) = (r.get(3)?, r.get(4)?);
                let score = if favorite { 10 } else if rating > 0 { rating } else { -i64::from(r.get(8)? || is_kind(&r.get::<_, String>(2)?, Kind::Screenshot)) };
                month.candidates.push(Candidate { id: r.get(1)?, day, score });
            }
        }
        months
            .into_iter()
            .map(|Reading { month, count, candidates, cities }| {
                let rows = best(candidates, covers).into_iter().map(|id| self.image(crate::types::ImageId(id))).collect::<Result<Vec<_>>>()?;
                let place = cities.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0))).map(|(city, _)| city.to_string());
                Ok(Chapter { month, count, covers: rows.into_iter().flatten().collect(), place })
            })
            .collect()
    }
}

/// The `n` best: by score, and among equals one from each day before a second from any, busiest day first.
fn best(candidates: Vec<Candidate>, n: usize) -> Vec<i64> {
    let mut size: HashMap<String, usize> = HashMap::new();
    for c in &candidates {
        *size.entry(c.day.clone()).or_default() += 1;
    }
    let mut seen: HashMap<(i64, String), usize> = HashMap::new();
    let mut order: Vec<(i64, usize, usize, i64)> = candidates
        .into_iter()
        .map(|c| {
            let busy = size[&c.day];
            let nth = seen.entry((c.score, c.day)).or_default();
            *nth += 1;
            (-c.score, *nth, usize::MAX - busy, c.id)
        })
        .collect();
    order.sort_unstable();
    order.into_iter().take(n).map(|o| o.3).collect()
}
