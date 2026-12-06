//! Memories built from when and where photos were taken: this week in past years, and trips away from home.
use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, Local, NaiveDate};
use serde::Serialize;

use crate::error::Result;
use crate::geo::{country_name, km, nearest};
use crate::store::{Moment, Store};

/// "This week" is today and this many days either side.
const WEEK_DAYS: i64 = 3;
/// Photos farther than this from home are away.
const AWAY_KM: f64 = 50.0;
/// Away photos further apart than this are separate trips.
const TRIP_GAP_SECS: i64 = 2 * 24 * 3600;
/// Fewer photos than this is an outing, not a trip.
const TRIP_MIN: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    ThisWeek,
    Trip,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Memory {
    pub kind: MemoryKind,
    pub title: String,
    /// First and last capture time, Unix seconds.
    pub start: i64,
    pub end: i64,
    /// Image ids, oldest first.
    pub ids: Vec<i64>,
    pub cover: i64,
}

fn memory(kind: MemoryKind, title: String, photos: &[&Moment]) -> Memory {
    let time = |m: &Moment| m.taken.unwrap_or_default();
    Memory { kind, title, start: time(photos[0]), end: time(photos[photos.len() - 1]), ids: photos.iter().map(|m| m.id.0).collect(), cover: photos[photos.len() / 2].id.0 }
}

fn local_day(secs: i64) -> Option<NaiveDate> {
    Some(chrono::DateTime::from_timestamp(secs, 0)?.with_timezone(&Local).date_naive())
}

/// Every memory as of today: this week in each past year (newest first), then trips (newest first).
pub fn memories(store: &Store) -> Result<Vec<Memory>> {
    memories_at(store, Local::now().date_naive())
}

/// [`memories`] with "today" given.
pub fn memories_at(store: &Store, today: NaiveDate) -> Result<Vec<Memory>> {
    let timeline = store.timeline()?;
    let dated: Vec<&Moment> = timeline.iter().filter(|m| m.taken.is_some()).collect();
    let mut out = this_week(&dated, today);
    out.extend(trips(&timeline, &dated).into_iter().rev());
    Ok(out)
}

fn this_week(dated: &[&Moment], today: NaiveDate) -> Vec<Memory> {
    let mut years: BTreeMap<i32, Vec<&Moment>> = BTreeMap::new();
    for &m in dated {
        let Some(day) = m.taken.and_then(local_day) else { continue };
        // The week can straddle New Year: a photo from Dec 30 is in next January's week.
        let year = (day.year() - 1..=day.year() + 1).find(|&y| {
            let anniversary = today.with_year(y).or_else(|| today.pred_opt()?.with_year(y)); // Feb 29
            anniversary.is_some_and(|a| (day - a).num_days().abs() <= WEEK_DAYS)
        });
        if let Some(y) = year.filter(|&y| y < today.year()) {
            years.entry(y).or_default().push(m);
        }
    }
    years.into_iter().rev().map(|(y, photos)| memory(MemoryKind::ThisWeek, format!("This week in {y}"), &photos)).collect()
}

/// Where most photos were taken: the mean position of the city with the most.
fn home(timeline: &[Moment]) -> Option<(f64, f64)> {
    let mut cities: HashMap<(&str, &str), (usize, f64, f64)> = HashMap::new();
    for (lat, lon) in timeline.iter().filter_map(|m| m.at) {
        if let Some(p) = nearest(lat, lon) {
            let e = cities.entry((p.cc, p.city)).or_default();
            *e = (e.0 + 1, e.1 + lat, e.2 + lon);
        }
    }
    let (n, lat, lon) = cities.into_values().max_by_key(|c| c.0)?;
    Some((lat / n as f64, lon / n as f64))
}

/// Runs of photos far from home, oldest first. Undated-place photos between two away photos belong to the trip.
fn trips(timeline: &[Moment], dated: &[&Moment]) -> Vec<Memory> {
    let Some((hlat, hlon)) = home(timeline) else { return Vec::new() };
    let mut out = Vec::new();
    let mut trip: Vec<&Moment> = Vec::new();
    let mut unplaced: Vec<&Moment> = Vec::new();
    let finish = |trip: &mut Vec<&Moment>, out: &mut Vec<Memory>| {
        if trip.len() >= TRIP_MIN {
            out.push(memory(MemoryKind::Trip, trip_title(trip), trip));
        }
        trip.clear();
    };
    for &m in dated {
        let t = m.taken.unwrap_or_default();
        let recent = trip.last().is_some_and(|last| t - last.taken.unwrap_or_default() <= TRIP_GAP_SECS);
        match m.at.map(|(lat, lon)| km(lat, lon, hlat, hlon) > AWAY_KM) {
            Some(true) => {
                if !recent {
                    finish(&mut trip, &mut out);
                }
                trip.append(&mut unplaced);
                trip.push(m);
            }
            Some(false) => {
                finish(&mut trip, &mut out);
                unplaced.clear();
            }
            None if recent => unplaced.push(m),
            None => unplaced.clear(),
        }
    }
    finish(&mut trip, &mut out);
    out
}

/// The one city, else the one country, else up to three countries by photos ("France, Italy & Spain").
fn trip_title(trip: &[&Moment]) -> String {
    let places: Vec<_> = trip.iter().filter_map(|m| m.at).filter_map(|(lat, lon)| nearest(lat, lon)).collect();
    let mut cities: Vec<_> = places.iter().map(|p| (p.cc, p.city)).collect();
    cities.sort_unstable();
    cities.dedup();
    if let [(_, city)] = cities[..] {
        return city.to_string();
    }
    let mut countries: Vec<(&str, usize)> = Vec::new();
    for p in &places {
        match countries.iter_mut().find(|c| c.0 == p.cc) {
            Some(c) => c.1 += 1,
            None => countries.push((p.cc, 1)),
        }
    }
    countries.sort_by_key(|c| std::cmp::Reverse(c.1));
    let names: Vec<&str> = countries.iter().take(3).map(|c| country_name(c.0).unwrap_or(c.0)).collect();
    match names[..] {
        [] => "A trip".into(),
        [one] => one.into(),
        [ref rest @ .., last] => format!("{} & {last}", rest.join(", ")),
    }
}
