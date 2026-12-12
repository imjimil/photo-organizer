//! Keeps XMP sidecars beside photos up to date with what changed in Opal (see `library::xmp`).
use crate::error::Result;
use crate::library::{xmp, CancelToken};
use crate::store::Store;
use crate::types::ImageId;

/// Contents handled per pass, so a big "write for every photo" never holds the store for long.
const BATCH: usize = 200;

#[derive(Debug, Default)]
pub struct SidecarReport {
    pub written: usize,
    /// The photo, its sidecar's path and why that could not be written (a read-only folder, a full disk).
    pub failed: Vec<(ImageId, String, String)>,
    /// Sidecars written or found up to date, so an earlier failure for them is over.
    pub ok: Vec<String>,
}

/// Writes the sidecars of every content changed since the last run, one per visible file. A file that cannot
/// be written is reported and skipped; the rest still are.
pub fn write_sidecars(store: &Store, cancel: &CancelToken) -> Result<SidecarReport> {
    let mut report = SidecarReport::default();
    loop {
        cancel.check()?;
        let batch = store.pending_xmp(BATCH)?;
        if batch.is_empty() {
            return Ok(report);
        }
        for h in &batch {
            let props = store.xmp_props(h)?;
            for row in store.images_for_hash(h)? {
                // A JPEG with its RAW behind it is one photo: the RAW's sidecar (the one Lightroom reads) gets the marks too.
                for photo in std::iter::once(&row.abs_path).chain(row.raw.as_ref()) {
                    let side = xmp::sidecar_for(photo);
                    let path = side.to_string_lossy().into_owned();
                    match write_one(&side, &props) {
                        Ok(()) => {
                            report.written += 1;
                            report.ok.push(path);
                        }
                        Err(e) => report.failed.push((row.id.clone(), path, e.to_string())),
                    }
                }
            }
            store.finish_xmp(h, &props)?;
        }
    }
}

/// Replaces Opal's properties in `side` (or makes it), through a temporary file so a crash never leaves half a
/// sidecar.
fn write_one(side: &std::path::Path, props: &xmp::Props) -> std::io::Result<()> {
    let existing = match std::fs::read(side) {
        // Not UTF-8 (UTF-16, binary): left alone rather than rewritten with replacement characters.
        Ok(b) => Some(String::from_utf8(b).map_err(|_| std::io::Error::other("Opal couldn't read the sidecar file that's there"))?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let text = xmp::render(existing.as_deref(), props).ok_or_else(|| std::io::Error::other("Opal couldn't read the sidecar file that's there"))?;
    if existing.as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    let part = side.with_file_name(format!("{}.opal-part", side.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, side)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}
