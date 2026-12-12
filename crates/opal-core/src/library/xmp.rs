//! XMP sidecars: Opal's ratings, tags, notes, people and edits, written beside a photo so a broken library or
//! another app (Lightroom, darktable, digiKam) still has them. Opal edits only its own properties in a file
//! another app wrote; every other byte stays as it was.
//!
//! Hand-written like the reader in `meta.rs`: XMP from these apps is regular enough, and the XML crates
//! that keep unknown markup byte for byte are heavy. shortcut: Opal's properties are found by their usual
//! prefixes (`xmp:`, `dc:`, `mwg-rs:`); a file that binds those namespaces to other prefixes keeps its
//! values and gets Opal's beside them. Upgrade to a namespace-aware parser if such files turn up.
use std::path::{Path, PathBuf};

pub const NS_OPAL: &str = "http://ns.opal.photos/1.0/";

/// A named face: `rect` is x y w h (top left, fractions) of the file's upright picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub name: String,
    pub rect: [f32; 4],
}

/// Opal's own values, under its namespace so a reinstall or another computer gets them back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpalProps {
    pub favorite: bool,
    /// 1 pick, -1 reject, 0 none.
    pub flag: i8,
    /// Stars of a rejected photo, which `xmp:Rating` (-1) cannot carry.
    pub stars: u8,
    pub turns: u8,
    pub crop: Option<[f32; 4]>,
    pub adjust: Option<[f32; 4]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props {
    /// `xmp:Rating`: 0..=5, -1 a reject (Lightroom's convention).
    pub rating: Option<i8>,
    /// `dc:subject`.
    pub tags: Vec<String>,
    /// `dc:description`, the default language.
    pub note: Option<String>,
    /// `mwg-rs:Regions`, faces.
    pub regions: Vec<Region>,
    /// The upright pixel size the regions apply to (`mwg-rs:AppliedToDimensions`).
    pub size: Option<(u32, u32)>,
    pub opal: OpalProps,
}

/// Where `photo`'s sidecar is: an existing `IMG.xmp` (unless it belongs to a RAW beside a non-RAW photo),
/// else an existing `IMG.EXT.xmp`, else `IMG.xmp` for RAW (Lightroom reads only that) and `IMG.EXT.xmp` for
/// anything else (so `IMG.JPG` and `IMG.HEIC` don't share one).
pub fn sidecar_for(photo: &Path) -> PathBuf {
    let ext = photo.extension().and_then(|e| e.to_str()).unwrap_or("");
    let short = photo.with_extension("xmp");
    let long = photo.with_extension(format!("{ext}.xmp"));
    let raw = super::decode::RAW_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str());
    let raw_sibling = || {
        let stem = photo.file_stem();
        photo.parent().and_then(|d| std::fs::read_dir(d).ok()).is_some_and(|entries| {
            entries.flatten().any(|e| {
                let p = e.path();
                p.file_stem() == stem && p.extension().and_then(|e| e.to_str()).is_some_and(|e| super::decode::RAW_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
            })
        })
    };
    if short.is_file() && (raw || !raw_sibling()) {
        short
    } else if long.is_file() || !raw {
        long
    } else {
        short
    }
}

/// A quarter turn counter-clockwise of a rect (fractions): undoes one of `Store::turn`'s clockwise quarters.
fn ccw([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [y, 1.0 - x - w, h, w]
}

fn cw([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [1.0 - y - h, x, h, w]
}

/// Where a face found in the edited picture (turned `turns` quarters clockwise, then cut to `crop`) is in the
/// file's stored pixels, as MWG regions are measured: before the EXIF `orientation` is applied.
pub fn region_in_file(rect: [f32; 4], turns: u8, crop: Option<[f32; 4]>, orientation: u8) -> [f32; 4] {
    let [x, y, w, h] = rect;
    let mut r = match crop {
        Some([cx, cy, cw, ch]) => [cx + x * cw, cy + y * ch, w * cw, h * ch],
        None => rect,
    };
    for _ in 0..turns % 4 {
        r = ccw(r);
    }
    let [x, y, w, h] = r;
    match orientation {
        2 => [1.0 - x - w, y, w, h],
        3 => [1.0 - x - w, 1.0 - y - h, w, h],
        4 => [x, 1.0 - y - h, w, h],
        5 => [y, x, h, w],
        6 => ccw(r),
        7 => [1.0 - y - h, 1.0 - x - w, h, w],
        8 => cw(r),
        _ => r,
    }
}

// ---- writing ----

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn num(v: f32) -> String {
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn nums(v: &[f32; 4]) -> String {
    v.iter().map(|&x| num(x)).collect::<Vec<_>>().join(" ")
}

/// A short, stable fingerprint of a note, so Opal can tell later whether the file's note is still the one it wrote.
fn fingerprint(s: &str) -> String {
    let h = s.trim().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

/// Opal's properties as elements, indented for a Description's children. `p` is what goes in the file (Opal's
/// values with what other apps wrote merged in); `own` is Opal's alone, recorded so the next write can tell
/// another app's changes from its own.
fn body(p: &Props, own: &Props) -> String {
    let mut out = String::new();
    let mut line = |s: String| {
        out.push_str("   ");
        out.push_str(&s);
        out.push('\n');
    };
    if let Some(r) = p.rating {
        line(format!("<xmp:Rating>{r}</xmp:Rating>"));
    }
    if !p.tags.is_empty() {
        let items: String = p.tags.iter().map(|t| format!("<rdf:li>{}</rdf:li>", esc(t))).collect();
        line(format!("<dc:subject><rdf:Bag>{items}</rdf:Bag></dc:subject>"));
    }
    if let Some(n) = &p.note {
        line(format!("<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:description>", esc(n)));
    }
    if !p.regions.is_empty() {
        let dims = p.size.map(|(w, h)| format!("<mwg-rs:AppliedToDimensions rdf:parseType=\"Resource\"><stDim:w>{w}</stDim:w><stDim:h>{h}</stDim:h><stDim:unit>pixel</stDim:unit></mwg-rs:AppliedToDimensions>")).unwrap_or_default();
        let items: String = p
            .regions
            .iter()
            .map(|r| {
                let [x, y, w, h] = r.rect;
                format!(
                    "<rdf:li rdf:parseType=\"Resource\"><mwg-rs:Name>{}</mwg-rs:Name><mwg-rs:Type>Face</mwg-rs:Type><mwg-rs:Area rdf:parseType=\"Resource\"><stArea:x>{}</stArea:x><stArea:y>{}</stArea:y><stArea:w>{}</stArea:w><stArea:h>{}</stArea:h><stArea:unit>normalized</stArea:unit></mwg-rs:Area></rdf:li>",
                    esc(&r.name), num(x + w / 2.0), num(y + h / 2.0), num(w), num(h)
                )
            })
            .collect();
        line("<opal:Regions>True</opal:Regions>".into());
        line(format!("<mwg-rs:Regions rdf:parseType=\"Resource\">{dims}<mwg-rs:RegionList><rdf:Bag>{items}</rdf:Bag></mwg-rs:RegionList></mwg-rs:Regions>"));
    }
    let o = &p.opal;
    if o.favorite {
        line("<opal:Favorite>True</opal:Favorite>".into());
    }
    if o.flag != 0 {
        line(format!("<opal:Flag>{}</opal:Flag>", o.flag));
    }
    if o.stars > 0 {
        line(format!("<opal:Stars>{}</opal:Stars>", o.stars.min(5)));
    }
    if !o.turns.is_multiple_of(4) {
        line(format!("<opal:Turns>{}</opal:Turns>", o.turns % 4));
    }
    if let Some(c) = &o.crop {
        line(format!("<opal:Crop>{}</opal:Crop>", nums(c)));
    }
    if let Some(a) = &o.adjust {
        line(format!("<opal:Adjust>{}</opal:Adjust>", nums(a)));
    }
    if let Some(r) = own.rating.filter(|&r| r != 0) {
        line(format!("<opal:WroteRating>{r}</opal:WroteRating>"));
    }
    if !own.tags.is_empty() {
        let items: String = own.tags.iter().map(|t| format!("<rdf:li>{}</rdf:li>", esc(t))).collect();
        line(format!("<opal:WroteTags><rdf:Bag>{items}</rdf:Bag></opal:WroteTags>"));
    }
    if let Some(n) = &own.note {
        line(format!("<opal:WroteNote>{}</opal:WroteNote>", fingerprint(n)));
    }
    out
}

/// Opal's values with what another app put in the file kept: a rating or note it changed stays while Opal has
/// none, and keywords Opal didn't write stay beside Opal's tags. A value that is still the one Opal wrote goes
/// when Opal clears it.
fn merge(p: &Props, text: &str) -> Props {
    let file = parse(text);
    let wrote_rating = value(text, "opal:WroteRating").and_then(|v| v.trim().parse::<i8>().ok());
    let wrote_tags: Vec<String> = element(text, "opal:WroteTags").map(items).unwrap_or_default();
    let wrote_note = value(text, "opal:WroteNote");
    let theirs_rating = file.rating.filter(|&r| r != 0 && Some(r) != wrote_rating);
    let theirs_note = file.note.filter(|n| Some(fingerprint(n)) != wrote_note);
    let mut tags = p.tags.clone();
    let mut seen: Vec<String> = p.tags.iter().chain(&wrote_tags).map(|t| t.to_lowercase()).collect();
    for t in file.tags {
        if !seen.contains(&t.to_lowercase()) {
            seen.push(t.to_lowercase());
            tags.push(t);
        }
    }
    Props {
        rating: if p.rating.unwrap_or(0) == 0 { theirs_rating.or(p.rating) } else { p.rating },
        note: p.note.clone().or(theirs_note),
        tags,
        ..p.clone()
    }
}

/// The namespaces `body` uses.
const NAMESPACES: &[(&str, &str)] = &[
    ("xmp", "http://ns.adobe.com/xap/1.0/"),
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("mwg-rs", "http://www.metadataworkinggroup.com/schemas/regions/"),
    ("stDim", "http://ns.adobe.com/xap/1.0/sType/Dimensions#"),
    ("stArea", "http://ns.adobe.com/xmp/sType/Area#"),
    ("opal", NS_OPAL),
];

/// Elements Opal owns, removed wherever they are before its own are written.
const OWNED_ELEMENTS: &[&str] = &["xmp:Rating", "dc:subject", "dc:description"];

/// A new packet with `p`, or `existing` with Opal's properties replaced by `p` and everything else kept.
/// `None` when `existing` isn't XMP Opal can edit safely (cut short, not well-formed, no `rdf:Description`): the
/// file is then left as it is.
pub fn render(existing: Option<&str>, p: &Props) -> Option<String> {
    let Some(text) = existing.filter(|t| !t.trim().is_empty()) else {
        let decls: String = NAMESPACES.iter().map(|(k, v)| format!("\n    xmlns:{k}=\"{v}\"")).collect();
        return Some(format!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Opal\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\"{decls}>\n{}  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>\n",
            body(p, p)
        ));
    };
    if !well_formed(text) || !text.contains("<rdf:Description") {
        return None;
    }
    // Edited with `\n` and written back the file's way, so a Windows file stays CRLF and every write is the same.
    let crlf = text.contains("\r\n");
    let lf;
    let text = if crlf {
        lf = text.replace("\r\n", "\n");
        lf.as_str()
    } else {
        text
    };
    let merged = merge(p, text);
    let mut text = text.to_string();
    // Faces another app tagged are kept unless Opal has its own to write, or wrote these itself.
    if !p.regions.is_empty() || value(&text, "opal:Regions").is_some() {
        text = remove_elements(&text, "mwg-rs:Regions");
    }
    for name in OWNED_ELEMENTS {
        text = remove_elements(&text, name);
    }
    text = remove_attribute(&text, "xmp:Rating");
    text = remove_attribute(&text, "dc:description");
    text = remove_prefixed(&text, "opal:");

    let start = text.find("<rdf:Description").expect("checked above");
    let tag_end = tag_end(&text, start);
    let self_closing = text[..tag_end].ends_with("/>");
    let open_end = if self_closing { tag_end - 2 } else { tag_end - 1 };
    let decls: String = NAMESPACES
        .iter()
        .filter(|(k, _)| !text[start..open_end].contains(&format!("xmlns:{k}=")))
        .map(|(k, v)| format!("\n    xmlns:{k}=\"{v}\""))
        .collect();
    let body = body(&merged, p);
    let out = if self_closing {
        format!("{}{decls}>\n{body}  </rdf:Description>{}", text[..open_end].trim_end(), &text[tag_end..])
    } else {
        let close = closing_description(&text, tag_end);
        // Opal's elements go last: on their own lines before a closing tag that has its own line.
        let line_start = text[..close].rfind('\n').map_or(close, |n| n + 1);
        let own_line = text[line_start..close].trim().is_empty();
        let at = if own_line { line_start } else { close };
        let (lead, trail) = if own_line || body.is_empty() { ("", "") } else { ("\n", "  ") };
        format!("{}{decls}{}{lead}{body}{trail}{}", &text[..open_end], &text[open_end..at], &text[at..])
    };
    let out = if crlf { out.replace('\n', "\r\n") } else { out };
    // A last guard: whatever went wrong above, a file that would come out broken is not written.
    well_formed(&out).then_some(out)
}

/// Whether `text` is one well-formed XML document: tags balanced and matching, attributes sound, nothing but
/// whitespace outside the root.
fn well_formed(text: &str) -> bool {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(text.trim_start_matches('\u{feff}'));
    reader.config_mut().enable_all_checks(true);
    let (mut depth, mut roots) = (0usize, 0usize);
    loop {
        match reader.read_event() {
            Err(_) => return false,
            Ok(Event::Eof) => return depth == 0 && roots == 1,
            Ok(Event::Start(e)) => {
                roots += usize::from(depth == 0);
                depth += 1;
                if e.attributes().any(|a| a.is_err()) {
                    return false;
                }
            }
            Ok(Event::Empty(e)) => {
                roots += usize::from(depth == 0);
                if e.attributes().any(|a| a.is_err()) {
                    return false;
                }
            }
            Ok(Event::End(_)) if depth == 0 => return false,
            Ok(Event::End(_)) => depth -= 1,
            Ok(Event::Text(t)) if depth == 0 && !t.as_ref().trim().is_empty() => return false,
            _ => {}
        }
    }
}

/// The next `</name>` from `from` (XML allows whitespace before its `>`): where it starts and ends.
fn close_tag(text: &str, from: usize, name: &str) -> Option<(usize, usize)> {
    let open = format!("</{name}");
    let mut at = from;
    loop {
        let i = at + text[at..].find(&open)?;
        let rest = &text[i + open.len()..];
        let gap = rest.len() - rest.trim_start().len();
        if rest[gap..].starts_with('>') {
            return Some((i, i + open.len() + gap + 1));
        }
        at = i + open.len();
    }
}

/// Byte just after the `>` ending the tag that starts at `start`, minding quoted values.
fn tag_end(text: &str, start: usize) -> usize {
    let mut quote = None;
    for (i, c) in text[start..].char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '>') => return start + i + 1,
            _ => {}
        }
    }
    text.len()
}

/// Where the `</rdf:Description>` closing the one opened before `from` starts (nested ones skipped).
fn closing_description(text: &str, from: usize) -> usize {
    let mut depth = 1;
    let mut at = from;
    loop {
        let open = text[at..].find("<rdf:Description").map(|i| at + i);
        let close = close_tag(text, at, "rdf:Description").map(|(c, _)| c);
        match (open, close) {
            (Some(o), Some(c)) if o < c => {
                let end = tag_end(text, o);
                if !text[..end].ends_with("/>") {
                    depth += 1;
                }
                at = end;
            }
            (_, Some(c)) => {
                depth -= 1;
                if depth == 0 {
                    return c;
                }
                at = c + 1;
            }
            _ => return text.len(),
        }
    }
}

/// Removes every `<name …>…</name>` and `<name …/>`, with the whitespace before it.
fn remove_elements(text: &str, name: &str) -> String {
    let mut out = text.to_string();
    let open = format!("<{name}");
    let mut from = 0;
    while let Some(i) = out[from..].find(&open).map(|i| from + i) {
        let next = out[i + open.len()..].chars().next();
        if !matches!(next, Some('>' | '/' | ' ' | '\n' | '\t' | '\r')) {
            from = i + open.len();
            continue;
        }
        let end = tag_end(&out, i);
        let stop = if out[..end].ends_with("/>") {
            end
        } else if let Some((_, stop)) = close_tag(&out, end, name) {
            stop
        } else {
            from = end; // unclosed: left alone (and the result refused)
            continue;
        };
        let begin = out[..i].trim_end_matches([' ', '\t', '\n', '\r']).len();
        out.replace_range(begin..stop, "");
        from = begin;
    }
    out
}

/// Removes `name="…"` attributes, with the whitespace before them.
fn remove_attribute(text: &str, name: &str) -> String {
    let mut out = text.to_string();
    for q in ['"', '\''] {
        let pat = format!("{name}={q}");
        let mut from = 0;
        while let Some(i) = out[from..].find(&pat).map(|i| from + i) {
            if !out[..i].chars().next_back().is_some_and(char::is_whitespace) {
                from = i + pat.len(); // part of a longer name: leave it
                continue;
            }
            let vstart = i + pat.len();
            let vend = out[vstart..].find(q).map_or(out.len(), |e| vstart + e + 1);
            let begin = out[..i].trim_end_matches([' ', '\t', '\n', '\r']).len();
            out.replace_range(begin..vend, "");
            from = begin;
        }
    }
    out
}

/// Removes every element and attribute named `prefix…` (`opal:`), and the prefix's declaration.
fn remove_prefixed(text: &str, prefix: &str) -> String {
    let name_at = |t: &str, i: usize| -> String { t[i..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '>' | '/' | '=')).collect() };
    let mut names: Vec<String> = text.match_indices(&format!("<{prefix}")).map(|(i, _)| name_at(text, i + 1)).collect();
    names.sort();
    names.dedup();
    let mut out = text.to_string();
    for n in &names {
        out = remove_elements(&out, n);
    }
    let mut attrs: Vec<String> = out
        .match_indices(prefix)
        .filter(|(i, _)| out[..*i].chars().next_back().is_some_and(char::is_whitespace))
        .map(|(i, _)| name_at(&out, i))
        .filter(|n| out.contains(&format!("{n}=")))
        .collect();
    attrs.sort();
    attrs.dedup();
    for a in &attrs {
        out = remove_attribute(&out, a);
    }
    remove_attribute(&out, &format!("xmlns:{}", prefix.trim_end_matches(':')))
}

// ---- reading ----

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The inside of the first `<name …>…</name>` in `text`.
fn element<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}");
    let mut from = 0;
    loop {
        let i = from + text[from..].find(&open)?;
        if !matches!(text[i + open.len()..].chars().next(), Some('>' | '/' | ' ' | '\n' | '\t' | '\r')) {
            from = i + open.len();
            continue;
        }
        let end = tag_end(text, i);
        if text[..end].ends_with("/>") {
            return Some(&text[i..end]); // attributes only
        }
        let stop = close_tag(text, end, name).map_or(text.len(), |(c, _)| c);
        return Some(&text[end..stop]);
    }
}

/// A simple property `name`, as an attribute (`name="v"`) or an element (`<name>v</name>`).
fn value(text: &str, name: &str) -> Option<String> {
    for q in ['"', '\''] {
        let pat = format!("{name}={q}");
        let mut from = 0;
        while let Some(i) = text[from..].find(&pat).map(|i| from + i) {
            if text[..i].chars().next_back().is_some_and(char::is_whitespace) {
                let v = &text[i + pat.len()..];
                return Some(unesc(&v[..v.find(q).unwrap_or(v.len())]));
            }
            from = i + pat.len();
        }
    }
    let inner = element(text, name)?;
    (!inner.starts_with('<')).then(|| unesc(inner.trim()))
}

/// The `rdf:li` items of a list, decoded.
fn items(list: &str) -> Vec<String> {
    list.split("<rdf:li")
        .skip(1)
        .filter_map(|item| {
            let (_, rest) = item.split_once('>')?;
            Some(unesc(rest.split("</rdf:li>").next()?.trim()))
        })
        .filter(|s| !s.is_empty())
        .collect()
}

fn four(s: &str) -> Option<[f32; 4]> {
    let v: Vec<f32> = s.split_whitespace().filter_map(|t| t.parse().ok()).collect();
    v.try_into().ok()
}

/// What `render` writes, and what Lightroom, darktable and digiKam write for the same things.
pub fn parse(xmp: &str) -> Props {
    // XML reads every line end as `\n` (XML 1.0, 2.11); a Windows sidecar's notes come back as they were typed.
    let xmp = &xmp.replace("\r\n", "\n").replace('\r', "\n");
    let rating = value(xmp, "xmp:Rating").and_then(|v| v.trim().parse::<f32>().ok()).map(|r| r.round() as i8).filter(|r| (-1..=5).contains(r));
    let tags = element(xmp, "dc:subject").map(items).unwrap_or_default();
    let note = element(xmp, "dc:description").and_then(|d| items(d).into_iter().next()).or_else(|| value(xmp, "dc:description")).filter(|n| !n.trim().is_empty());
    let regions_xml = element(xmp, "mwg-rs:Regions").unwrap_or("");
    let size = element(regions_xml, "mwg-rs:AppliedToDimensions").and_then(|d| {
        let get = |k| value(d, k).or_else(|| value(regions_xml, k)).and_then(|v| v.trim().parse::<f32>().ok());
        Some((get("stDim:w")? as u32, get("stDim:h")? as u32))
    });
    let list = element(regions_xml, "mwg-rs:RegionList").unwrap_or("");
    let regions = list
        .split("<rdf:li")
        .skip(1)
        .filter_map(|item| {
            let name = value(item, "mwg-rs:Name").filter(|n| !n.is_empty())?;
            if value(item, "mwg-rs:Type").is_some_and(|t| t != "Face") {
                return None;
            }
            let area = element(item, "mwg-rs:Area")?;
            let get = |k| value(area, k).and_then(|v| v.trim().parse::<f32>().ok());
            let (cx, cy, w, h) = (get("stArea:x")?, get("stArea:y")?, get("stArea:w")?, get("stArea:h")?);
            Some(Region { name, rect: [cx - w / 2.0, cy - h / 2.0, w, h] })
        })
        .collect();
    let opal = OpalProps {
        favorite: value(xmp, "opal:Favorite").is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1"),
        flag: value(xmp, "opal:Flag").and_then(|v| v.trim().parse().ok()).filter(|f: &i8| (-1..=1).contains(f)).unwrap_or(0),
        stars: value(xmp, "opal:Stars").and_then(|v| v.trim().parse::<u8>().ok()).map_or(0, |s| s.min(5)),
        turns: value(xmp, "opal:Turns").and_then(|v| v.trim().parse::<u8>().ok()).map_or(0, |t| t % 4),
        crop: value(xmp, "opal:Crop").and_then(|v| four(&v)),
        adjust: value(xmp, "opal:Adjust").and_then(|v| four(&v)),
    };
    Props { rating, tags, note, regions, size, opal }
}
