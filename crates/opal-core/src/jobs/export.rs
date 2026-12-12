//! Export: new files made from photos, for sharing or for another app. The originals are only read, and nothing
//! in the destination is ever replaced: a name that's taken gets " (2)", " (3)"….
use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone};
use image::ImageEncoder;

use crate::error::{Error, Result};
use crate::library::{adjust, decode, is_video, meta, turned, xmp, CancelToken};
use crate::store::Store;
use crate::types::ImageId;

#[derive(Clone, Debug, PartialEq)]
pub enum Format {
    /// The file as it is, byte for byte (edits, size and the metadata switches don't apply).
    Original,
    Jpeg { quality: u8 },
    Png,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Naming {
    /// The photo's own file name.
    Original,
    /// When it was taken: "2023-07-14 15.04.05".
    DateTime,
    /// "Summer 1", "Summer 2"… in the order given.
    Title(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportOptions {
    pub format: Format,
    /// Longest edge in pixels; never larger than the picture. `None`: full size.
    pub long_edge: Option<u32>,
    /// With crop, turns and light and color.
    pub edits: bool,
    /// GPS position (JPEG and PNG).
    pub location: bool,
    /// Date taken, camera, and (JPEG) rating, tags and note as XMP.
    pub metadata: bool,
    pub naming: Naming,
    /// A Live Photo's motion goes beside its still, under the same name.
    pub live_video: bool,
    /// With originals: a JPEG's RAW goes beside it, under the same name.
    pub raw: bool,
}

#[derive(Debug, Default)]
pub struct ExportReport {
    pub written: Vec<PathBuf>,
    pub failed: Vec<(ImageId, String)>,
    /// Stopped before the end; what was written stays (whole files only).
    pub stopped: bool,
}

/// Exports `ids` into `dest` in the order given. One file failing is reported and the rest go on.
/// `progress(done, total)` follows along; `cancel` stops it between files.
pub fn export(store: &Store, ids: &[ImageId], opts: &ExportOptions, dest: &Path, cancel: &CancelToken, progress: &dyn Fn(usize, usize)) -> Result<ExportReport> {
    let mut report = ExportReport::default();
    for (i, id) in ids.iter().enumerate() {
        progress(i, ids.len());
        if cancel.check().is_err() {
            report.stopped = true;
            return Ok(report);
        }
        match one(store, id, i, opts, dest) {
            Ok(mut paths) => report.written.append(&mut paths),
            Err(e) => report.failed.push((id.clone(), e.to_string())),
        }
    }
    progress(ids.len(), ids.len());
    Ok(report)
}

fn one(store: &Store, id: &ImageId, index: usize, opts: &ExportOptions, dest: &Path) -> Result<Vec<PathBuf>> {
    let row = store.image(id.clone())?.ok_or_else(|| Error::NotFound("This photo is no longer in the library".into()))?;
    let src = &row.abs_path;
    let ext_of = |p: &Path| p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = match &opts.naming {
        Naming::Original => src.file_stem().map_or_else(|| "Photo".to_string(), |s| s.to_string_lossy().into_owned()),
        Naming::DateTime => Local.timestamp_opt(row.taken_at.unwrap_or(row.file.mtime), 0).earliest().map_or_else(|| "Photo".into(), |d| d.format("%Y-%m-%d %H.%M.%S").to_string()),
        Naming::Title(t) => format!("{} {}", safe_name(t), index + 1),
    };
    let copy = matches!(opts.format, Format::Original) || is_video(src);
    let ext = match opts.format {
        _ if copy => ext_of(src),
        Format::Jpeg { .. } => "jpg".into(),
        Format::Png => "png".into(),
        Format::Original => unreachable!(),
    };
    // A motion file carries the place as well and is copied as it is: without location, it stays behind.
    let motion = row.live.as_ref().filter(|_| opts.live_video && !is_video(src) && (opts.location || copy));
    // A RAW is an original: it goes with originals only, never beside a converted copy.
    let raw = row.raw.as_ref().filter(|_| opts.raw && matches!(opts.format, Format::Original));
    let beside: Vec<&PathBuf> = motion.into_iter().chain(raw).collect();
    // A free name for the still, and for what goes beside it.
    let exts: Vec<String> = beside.iter().map(|p| ext_of(p)).collect();
    let base = free_name(dest, &stem, &ext, &exts);
    let still = with_ext(&base, &ext);
    // Copies stream file to file: a video can be larger than memory.
    if copy {
        write_new(&still, |part| stream(src, part))?;
    } else {
        let bytes = render(store, &row, opts)?;
        write_new(&still, |part| std::fs::write(part, &bytes))?;
    }
    let mut out = vec![still];
    for (p, e) in beside.iter().zip(&exts) {
        let to = with_ext(&base, e);
        write_new(&to, |part| stream(p, part))?;
        out.push(to);
    }
    Ok(out)
}

fn with_ext(base: &Path, ext: &str) -> PathBuf {
    if ext.is_empty() { base.to_path_buf() } else { PathBuf::from(format!("{}.{ext}", base.display())) }
}

/// `dest/stem`, or `dest/stem (n)`, such that no file with `ext` (nor any of `beside`) is there yet.
fn free_name(dest: &Path, stem: &str, ext: &str, beside: &[String]) -> PathBuf {
    (1..)
        .map(|n| dest.join(if n == 1 { stem.to_string() } else { format!("{stem} ({n})") }))
        .find(|b| !with_ext(b, ext).exists() && beside.iter().all(|m| !with_ext(b, m).exists()))
        .expect("some name is free")
}

/// Copies bytes only (`fs::copy` would carry a read-only flag over, and Windows can't remove a read-only part).
fn stream(from: &Path, to: &Path) -> std::io::Result<()> {
    std::io::copy(&mut std::fs::File::open(from)?, &mut std::fs::File::create(to)?).map(drop)
}

/// Writes a file that must not exist yet (`fill` writes the `.opal-part` beside it), so a cut-off export leaves no
/// broken file.
fn write_new(to: &Path, fill: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<()> {
    let part = to.with_file_name(format!("{}.opal-part", to.file_name().unwrap_or_default().to_string_lossy()));
    if let Err(e) = fill(&part) {
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    let taken = || Error::InvalidInput(format!("{} appeared while exporting", to.display()));
    // A hard link fails if the name is taken, where a rename would replace it.
    match std::fs::hard_link(&part, to) {
        Ok(()) => {
            let _ = std::fs::remove_file(&part);
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let _ = std::fs::remove_file(&part);
            Err(taken())
        }
        // No hard links (FAT and exFAT drives): check, then rename.
        Err(_) if to.exists() => {
            let _ = std::fs::remove_file(&part);
            Err(taken())
        }
        Err(_) => std::fs::rename(&part, to).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            e.into()
        }),
    }
}

/// A title as a file name: path separators and what Windows refuses become '-', no dots or spaces at the ends.
fn safe_name(title: &str) -> String {
    let s: String = title.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let s = s.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if s.is_empty() { "Photo".into() } else { s.to_string() }
}

/// The picture as it should look (its edits, at the size asked), encoded with the metadata asked for.
fn render(store: &Store, row: &crate::store::ImageRow, opts: &ExportOptions) -> Result<Vec<u8>> {
    let edit = if opts.edits { row.edit } else { Default::default() };
    let img = match opts.long_edge {
        // A crop shows less of the picture: read it larger so the cut still fills the edge (as `ensure_edited`).
        Some(edge) => {
            let share = edit.crop.map_or(1.0, |[_, _, w, h]| w.max(h).clamp(0.05, 1.0));
            decode::open_max(&row.abs_path, ((edge as f32 / share).ceil() as u32).min(edge.saturating_mul(8)))?
        }
        None => decode::open_max(&row.abs_path, u32::MAX)?,
    };
    let img = crate::library::cropped(turned(img, edit.turns), edit.crop);
    let img = match opts.long_edge {
        Some(edge) if img.width().max(img.height()) > edge => img.resize(edge, edge, image::imageops::FilterType::Lanczos3),
        _ => img,
    };
    let img = if edit.adjust == [0.0; 4] { img } else { adjust::apply(&img, edit.adjust) };

    let facts = meta::read(&row.abs_path).facts;
    let exif = exif_block(opts.metadata.then_some(row.taken_at).flatten(), opts.metadata.then_some(&facts), opts.location.then_some(facts.lat.zip(facts.lon)).flatten())?;
    let mut out = Vec::new();
    let enc_err = |e: image::ImageError| Error::Image(e.to_string());
    let rgb = img.to_rgb8();
    match opts.format {
        Format::Jpeg { quality } => {
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
            if let Some(e) = exif {
                enc.set_exif_metadata(e).map_err(|e| Error::Image(e.to_string()))?;
            }
            enc.write_image(&rgb, rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).map_err(enc_err)?;
            if opts.metadata {
                let mut props = store.xmp_props(&row.file.content_hash)?;
                // Faces are placed on the original's pixels, and Opal's own edits are already in these pixels.
                props.regions.clear();
                props.size = None;
                props.opal = Default::default();
                if let Some(packet) = xmp::render(None, &props) {
                    out = with_xmp(out, &packet);
                }
            }
        }
        Format::Png => {
            let mut enc = image::codecs::png::PngEncoder::new(&mut out);
            if let Some(e) = exif {
                enc.set_exif_metadata(e).map_err(|e| Error::Image(e.to_string()))?;
            }
            enc.write_image(&rgb, rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).map_err(enc_err)?;
        }
        Format::Original => unreachable!("originals are copied"),
    }
    Ok(out)
}

/// A TIFF-form EXIF block (for the encoders' APP1 / eXIf) with what was asked for, or `None` when that's nothing.
/// The pixels are already upright, so there is no orientation (1, as taken).
fn exif_block(taken: Option<i64>, facts: Option<&meta::Facts>, at: Option<(f64, f64)>) -> Result<Option<Vec<u8>>> {
    use exif::{Field, In, Rational, Tag, Value};
    let ascii = |tag, s: &str| Field { tag, ifd_num: In::PRIMARY, value: Value::Ascii(vec![s.as_bytes().to_vec()]) };
    let dms = |v: f64| {
        let v = v.abs();
        let (d, m) = (v.trunc(), (v.fract() * 60.0).trunc());
        let s = ((v * 3600.0 - d * 3600.0 - m * 60.0) * 1000.0).round() as u32;
        Value::Rational(vec![Rational { num: d as u32, denom: 1 }, Rational { num: m as u32, denom: 1 }, Rational { num: s, denom: 1000 }])
    };
    let mut fields = Vec::new();
    if let Some(d) = taken.and_then(|t| Local.timestamp_opt(t, 0).earliest()) {
        let text = d.format("%Y:%m:%d %H:%M:%S").to_string();
        fields.push(ascii(Tag::DateTimeOriginal, &text));
        fields.push(ascii(Tag::OffsetTimeOriginal, &d.format("%:z").to_string()));
    }
    if let Some(f) = facts {
        fields.extend(f.make.as_deref().map(|m| ascii(Tag::Make, m)));
        fields.extend(f.model.as_deref().map(|m| ascii(Tag::Model, m)));
    }
    if let Some((lat, lon)) = at {
        fields.push(ascii(Tag::GPSLatitudeRef, if lat < 0.0 { "S" } else { "N" }));
        fields.push(Field { tag: Tag::GPSLatitude, ifd_num: In::PRIMARY, value: dms(lat) });
        fields.push(ascii(Tag::GPSLongitudeRef, if lon < 0.0 { "W" } else { "E" }));
        fields.push(Field { tag: Tag::GPSLongitude, ifd_num: In::PRIMARY, value: dms(lon) });
    }
    if fields.is_empty() {
        return Ok(None);
    }
    let mut w = exif::experimental::Writer::new();
    for f in &fields {
        w.push_field(f);
    }
    let mut tiff = std::io::Cursor::new(Vec::new());
    w.write(&mut tiff, false).map_err(|e| Error::Image(e.to_string()))?;
    Ok(Some(tiff.into_inner()))
}

/// `jpeg` with an XMP APP1 segment right after its start marker (where readers look for it).
fn with_xmp(jpeg: Vec<u8>, packet: &str) -> Vec<u8> {
    const NS: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
    let len = 2 + NS.len() + packet.len();
    if len > u16::MAX as usize || jpeg.len() < 2 {
        return jpeg; // shortcut: a packet over 64 KB (thousands of tags) is left out; extended XMP would carry it
    }
    let mut out = Vec::with_capacity(jpeg.len() + len + 2);
    out.extend_from_slice(&jpeg[..2]);
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&(len as u16).to_be_bytes());
    out.extend_from_slice(NS);
    out.extend_from_slice(packet.as_bytes());
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// About how many bytes `export` would write, to show before it runs. Originals and videos are their size;
/// re-encoded photos are their pixels (after crop and size) times a typical bytes-per-pixel for the format.
pub fn estimate(store: &Store, ids: &[ImageId], opts: &ExportOptions) -> Result<u64> {
    // Bytes per pixel of JPEG at each quality, for camera and phone photos (see DESIGN.md, Export).
    const JPEG: [(u8, f64); 6] = [(50, 0.10), (70, 0.15), (80, 0.20), (90, 0.32), (95, 0.50), (100, 1.0)];
    let bpp = match opts.format {
        Format::Jpeg { quality } => {
            let q = quality.clamp(50, 100);
            let i = JPEG.iter().position(|&(at, _)| at >= q).unwrap_or(JPEG.len() - 1).max(1);
            let ((q0, b0), (q1, b1)) = (JPEG[i - 1], JPEG[i]);
            b0 + (b1 - b0) * f64::from(q - q0.min(q)) / f64::from(q1 - q0)
        }
        Format::Png => 2.0,
        Format::Original => 0.0,
    };
    let mut total = 0u64;
    for id in ids {
        let Some(row) = store.image(id.clone())? else { continue };
        let motion = row.live.as_ref().filter(|_| opts.live_video).and_then(|m| std::fs::metadata(m).ok()).map_or(0, |m| m.len());
        if matches!(opts.format, Format::Original) || is_video(&row.abs_path) {
            let raw = row.raw.as_ref().filter(|_| opts.raw && matches!(opts.format, Format::Original)).and_then(|r| std::fs::metadata(r).ok()).map_or(0, |m| m.len());
            total += row.file.size + motion + raw;
            continue;
        }
        let (w, h) = (f64::from(row.file.width.unwrap_or(0)), f64::from(row.file.height.unwrap_or(0)));
        let (w, h) = match row.edit.crop.filter(|_| opts.edits) {
            Some([_, _, cw, ch]) => (w * f64::from(cw), h * f64::from(ch)),
            None => (w, h),
        };
        let scale = opts.long_edge.map_or(1.0, |e| (f64::from(e) / w.max(h).max(1.0)).min(1.0));
        total += (w * h * scale * scale * bpp) as u64 + motion;
    }
    Ok(total)
}
