//! What a photo knows about itself: when it was taken, with what, where, and which way is up.
//! Read from EXIF (JPEG, TIFF, HEIF/HEIC, PNG, WebP); screenshots and messenger images without EXIF usually
//! carry their date in the file name instead.
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use chrono::{FixedOffset, Local, NaiveDate, NaiveDateTime, TimeZone};
use exif::{Exif, In, Tag, Value};

/// Where a capture time came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakenFrom {
    Exif,
    Name,
    /// A Google Takeout sidecar.
    Takeout,
}

impl TakenFrom {
    pub fn as_str(self) -> &'static str {
        match self {
            TakenFrom::Exif => "exif",
            TakenFrom::Name => "name",
            TakenFrom::Takeout => "takeout",
        }
    }
}

/// Facts about the content itself, the same for every copy of it.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub f_number: Option<f32>,
    /// Shutter speed as photographers write it: "1/250", "2".
    pub exposure: Option<String>,
    pub iso: Option<u32>,
    pub focal_mm: Option<f32>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// EXIF orientation, 1 (upright) to 8.
    pub orientation: u8,
    /// Length of a video; `None` for photos.
    pub duration_ms: Option<u64>,
}

impl Default for Facts {
    fn default() -> Self {
        Facts { make: None, model: None, lens: None, f_number: None, exposure: None, iso: None, focal_mm: None, lat: None, lon: None, orientation: 1, duration_ms: None }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    /// Capture time, Unix seconds.
    pub taken_at: Option<i64>,
    pub taken_from: Option<TakenFrom>,
    pub facts: Facts,
    /// `xmp:Rating` from a sidecar or the file's own XMP: 0–5 stars, −1 for a Lightroom reject.
    pub xmp_rating: Option<i8>,
    /// Keywords (`dc:subject`) from the same XMP.
    pub xmp_keywords: Vec<String>,
    /// The description (`dc:description`): a note.
    pub xmp_note: Option<String>,
    /// Opal's own values from a sidecar it wrote (favorite, flag, turns, crop, adjust).
    pub xmp_opal: Option<super::xmp::OpalProps>,
}

/// Everything known about `path`. Never fails: a file without readable metadata has none.
pub fn read(path: &Path) -> Meta {
    let xmp = super::xmp::parse(&String::from_utf8_lossy(&xmp_packet(path).unwrap_or_default()));
    let opal = (xmp.opal != super::xmp::OpalProps::default()).then_some(xmp.opal);
    let mut m = Meta { xmp_rating: xmp.rating, xmp_keywords: xmp.tags, xmp_note: xmp.note, xmp_opal: opal, ..read_own(path) };
    if let Some(t) = super::takeout::for_photo(path) {
        with_takeout(&mut m, t);
    }
    m
}

/// Google's values fill only what the file doesn't say: its camera date beats Google's, a date in the name doesn't.
fn with_takeout(m: &mut Meta, t: super::takeout::TakeoutMeta) {
    if m.taken_from != Some(TakenFrom::Exif) && t.taken_at.is_some() {
        m.taken_at = t.taken_at;
        m.taken_from = Some(TakenFrom::Takeout);
    }
    if let (None, Some((la, lo))) = (m.facts.lat, t.geo) {
        m.facts.lat = Some(la);
        m.facts.lon = Some(lo);
    }
    // Marks and notes go through the XMP route, which applies them only while Opal has none for the photo.
    if t.favorited && m.xmp_opal.is_none() {
        m.xmp_opal = Some(super::xmp::OpalProps { favorite: true, ..Default::default() });
    }
    if m.xmp_note.is_none() {
        m.xmp_note = t.description;
    }
}

/// The XMP of `<photo>.xmp` (Lightroom), `<photo>.<ext>.xmp` (darktable), else the packet near the start of the
/// file itself (JPEG APP1, PNG iTXt, TIFF/RAW tag 700, MP4 uuid box).
fn xmp_packet(path: &Path) -> Option<Vec<u8>> {
    // The one Opal would write to, so a JPEG beside a RAW never reads the RAW's.
    if let Ok(bytes) = std::fs::read(super::xmp::sidecar_for(path)) {
        return Some(bytes);
    }
    let mut head = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(File::open(path).ok()?, 512 * 1024), &mut head).ok()?;
    let start = find(&head, b"<x:xmpmeta")?;
    let end = find(&head[start..], b"</x:xmpmeta>").map_or(head.len(), |e| start + e);
    Some(head[start..end].to_vec())
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn read_own(path: &Path) -> Meta {
    if super::is_video(path) {
        return video(path);
    }
    let exif = File::open(path).ok().and_then(|f| exif::Reader::new().read_from_container(&mut BufReader::new(f)).ok());
    let facts = exif.as_ref().map(facts).unwrap_or_default();
    if let Some(t) = exif.as_ref().and_then(capture_time) {
        return Meta { taken_at: Some(t), taken_from: Some(TakenFrom::Exif), facts, ..Default::default() };
    }
    let from_name = path.file_name().and_then(|n| n.to_str()).and_then(date_from_name).and_then(local_seconds);
    Meta { taken_at: from_name, taken_from: from_name.map(|_| TakenFrom::Name), facts, ..Default::default() }
}

/// QuickTime/MP4 metadata: creation time (UTC in the file), place (ISO 6709), camera, duration. Videos are
/// stored upright by the player, so their orientation is always 1 here.
fn video(path: &Path) -> Meta {
    use nom_exif::{EntryValue, MediaParser, MediaSource, TrackInfoTag};
    let info = MediaSource::open(path).ok().and_then(|ms| MediaParser::new().parse_track(ms).ok());
    let Some(info) = info else {
        let from_name = path.file_name().and_then(|n| n.to_str()).and_then(date_from_name).and_then(local_seconds);
        return Meta { taken_at: from_name, taken_from: from_name.map(|_| TakenFrom::Name), facts: Facts::default(), ..Default::default() };
    };
    let text = |tag| info.get(tag).and_then(EntryValue::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    // An unset MP4 creation time decodes to 1904-01-01 (negative here): that means "unknown".
    let taken = match info.get(TrackInfoTag::CreateDate) {
        Some(EntryValue::DateTime(t)) => Some(t.timestamp()),
        Some(EntryValue::NaiveDateTime(t)) => Some(t.and_utc().timestamp()),
        _ => None,
    }
    .filter(|&t| t > 0);
    let (lat, lon) = info
        .gps_info()
        .and_then(|g| Some((g.latitude.to_decimal_degrees()? * g.latitude_ref.sign(), g.longitude.to_decimal_degrees()? * g.longitude_ref.sign())))
        .filter(|(la, lo)| (*la != 0.0 || *lo != 0.0) && la.abs() <= 90.0 && lo.abs() <= 180.0)
        .unzip();
    let facts = Facts {
        make: text(TrackInfoTag::Make),
        model: text(TrackInfoTag::Model),
        lat,
        lon,
        duration_ms: info.get(TrackInfoTag::DurationMs).and_then(EntryValue::as_u64),
        ..Facts::default()
    };
    match taken {
        Some(t) => Meta { taken_at: Some(t), taken_from: Some(TakenFrom::Exif), facts, ..Default::default() },
        None => {
            let from_name = path.file_name().and_then(|n| n.to_str()).and_then(date_from_name).and_then(local_seconds);
            Meta { taken_at: from_name, taken_from: from_name.map(|_| TakenFrom::Name), facts, ..Default::default() }
        }
    }
}

/// Wall-clock time without an offset, read in this machine's time zone (as Apple Photos does).
fn local_seconds(t: NaiveDateTime) -> Option<i64> {
    Local.from_local_datetime(&t).earliest().map(|d| d.timestamp())
}

fn text(e: &Exif, tag: Tag) -> Option<String> {
    match &e.get_field(tag, In::PRIMARY)?.value {
        Value::Ascii(v) => {
            let s = String::from_utf8_lossy(v.first()?).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
            (!s.is_empty()).then_some(s)
        }
        _ => None,
    }
}

fn rationals(e: &Exif, tag: Tag) -> Option<Vec<f64>> {
    match &e.get_field(tag, In::PRIMARY)?.value {
        Value::Rational(v) if !v.is_empty() => Some(v.iter().map(|r| r.to_f64()).collect()),
        _ => None,
    }
}

fn one_decimal(x: f64) -> Option<f32> {
    (x.is_finite() && x > 0.0).then(|| ((x * 10.0).round() / 10.0) as f32)
}

fn capture_time(e: &Exif) -> Option<i64> {
    let tags = [
        (Tag::DateTimeOriginal, Tag::OffsetTimeOriginal),
        (Tag::DateTimeDigitized, Tag::OffsetTimeDigitized),
        (Tag::DateTime, Tag::OffsetTime),
    ];
    tags.into_iter().find_map(|(tag, offset_tag)| {
        let mut dt = exif::DateTime::from_ascii(text(e, tag)?.as_bytes()).ok()?;
        if let Some(off) = text(e, offset_tag) {
            let _ = dt.parse_offset(off.as_bytes());
        }
        let wall = valid(dt.year.into(), dt.month.into(), dt.day.into(), dt.hour.into(), dt.minute.into(), dt.second.into())?;
        match dt.offset {
            Some(min) => FixedOffset::east_opt(i32::from(min) * 60)?.from_local_datetime(&wall).single().map(|d| d.timestamp()),
            None => local_seconds(wall),
        }
    })
}

fn facts(e: &Exif) -> Facts {
    let coord = |tag, ref_tag, negative: &str| {
        let v = rationals(e, tag)?;
        let deg = v.first()? + v.get(1).unwrap_or(&0.0) / 60.0 + v.get(2).unwrap_or(&0.0) / 3600.0;
        let sign = if text(e, ref_tag).is_some_and(|r| r.eq_ignore_ascii_case(negative)) { -1.0 } else { 1.0 };
        deg.is_finite().then_some(sign * deg)
    };
    let (lat, lon) = match (coord(Tag::GPSLatitude, Tag::GPSLatitudeRef, "S"), coord(Tag::GPSLongitude, Tag::GPSLongitudeRef, "W")) {
        // 0,0 is what some cameras write when they had no fix.
        (Some(la), Some(lo)) if (la != 0.0 || lo != 0.0) && la.abs() <= 90.0 && lo.abs() <= 180.0 => (Some(la), Some(lo)),
        _ => (None, None),
    };
    let exposure = rationals(e, Tag::ExposureTime).and_then(|v| v.first().copied()).filter(|s| s.is_finite() && *s > 0.0).map(|s| {
        if s < 1.0 {
            format!("1/{}", (1.0 / s).round())
        } else {
            format!("{}", (s * 10.0).round() / 10.0)
        }
    });
    let uint = |tag| e.get_field(tag, In::PRIMARY).and_then(|f| f.value.get_uint(0));
    Facts {
        make: text(e, Tag::Make),
        model: text(e, Tag::Model),
        lens: text(e, Tag::LensModel),
        f_number: rationals(e, Tag::FNumber).and_then(|v| one_decimal(v[0])),
        exposure,
        iso: uint(Tag::PhotographicSensitivity).filter(|&i| i > 0),
        focal_mm: rationals(e, Tag::FocalLength).and_then(|v| one_decimal(v[0])),
        lat,
        lon,
        orientation: uint(Tag::Orientation).filter(|o| (1..=8).contains(o)).map_or(1, |o| o as u8),
        duration_ms: None,
    }
}

/// A plausible photo date and time, or `None`.
fn valid(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> Option<NaiveDateTime> {
    (1900..=2100).contains(&y).then(|| NaiveDate::from_ymd_opt(y, mo, d)?.and_hms_opt(h, mi, s)).flatten()
}

/// The date (and time, when present) in a file name such as `Screenshot 2024-05-01 at 10.12.33 PM.png`,
/// `IMG_20240501_101233.jpg`, `PXL_20240501_101233123.jpg` or `trip 2019-08-14.jpg` (midday when no time).
pub fn date_from_name(name: &str) -> Option<NaiveDateTime> {
    let b = name.as_bytes();
    (0..b.len()).find_map(|i| (i == 0 || !b[i - 1].is_ascii_digit()).then(|| date_at(b, i)).flatten())
}

fn date_at(b: &[u8], start: usize) -> Option<NaiveDateTime> {
    let mut i = start;
    let num = |i: &mut usize, n: usize| -> Option<u32> {
        let s = b.get(*i..*i + n)?;
        if !s.iter().all(u8::is_ascii_digit) {
            return None;
        }
        *i += n;
        std::str::from_utf8(s).ok()?.parse().ok()
    };
    let sep = |i: &mut usize, allowed: &[u8]| -> Option<u8> {
        let c = *b.get(*i)?;
        allowed.contains(&c).then(|| {
            *i += 1;
            c
        })
    };
    let year = num(&mut i, 4)?;
    let s1 = sep(&mut i, b"-_.");
    let month = num(&mut i, 2)?;
    if let Some(c) = s1 {
        sep(&mut i, &[c])?;
    }
    let day = num(&mut i, 2)?;
    let date_only = |i: usize| (!b.get(i).is_some_and(u8::is_ascii_digit)).then(|| valid(year as i32, month, day, 12, 0, 0)).flatten();
    // Time: separated from the date by " ", "_", "-", "T" or " at ".
    let mut t = i;
    if b[t..].starts_with(b" at ") {
        t += 4;
    } else if sep(&mut t, b" _-T").is_none() && s1.is_some() {
        return date_only(i);
    }
    let Some(h) = num(&mut t, 2) else { return date_only(i) };
    let s2 = sep(&mut t, b".:-");
    let Some(mi) = num(&mut t, 2) else { return date_only(i) };
    if let Some(c) = s2 {
        if sep(&mut t, &[c]).is_none() {
            return date_only(i);
        }
    }
    let Some(sec) = num(&mut t, 2) else { return date_only(i) };
    let pm = b[t..].len() >= 3 && b[t] == b' ' && b[t + 1..t + 3].eq_ignore_ascii_case(b"PM");
    let am = b[t..].len() >= 3 && b[t] == b' ' && b[t + 1..t + 3].eq_ignore_ascii_case(b"AM");
    let h = match (pm, am) {
        (true, _) if h < 12 => h + 12,
        (_, true) if h == 12 => 0,
        _ => h,
    };
    valid(year as i32, month, day, h, mi, sec).or_else(|| date_only(i))
}
