//! HEIC/HEIF/AVIF, camera RAW and video poster frames on Linux, through the tools a distribution packages, when
//! they're installed: `heif-dec` (libheif), `dcraw` and `ffmpeg`. Without one, the error says what to install.
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use image::DynamicImage;

use super::{ext, RAW_EXTENSIONS};

/// Runs `tool`, giving its standard output; a missing tool is the `needs` message.
fn run(tool: &str, args: &[&std::ffi::OsStr], needs: &str) -> Result<Vec<u8>, String> {
    let out = Command::new(tool).args(args).stdin(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            needs.to_string()
        } else {
            format!("{tool}: {e}")
        }
    })?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{tool} could not read it: {}", why.lines().last().unwrap_or("").trim()));
    }
    Ok(out.stdout)
}

fn bounded(img: DynamicImage, max_edge: Option<u32>) -> DynamicImage {
    match max_edge {
        Some(m) if img.width().max(img.height()) > m => img.resize(m, m, image::imageops::FilterType::Lanczos3),
        _ => img,
    }
}

fn decoded(bytes: &[u8]) -> Result<DynamicImage, String> {
    image::load_from_memory(bytes).map_err(|e| e.to_string())
}

const HEIF_NEEDS: &str = "HEIC needs libheif's heif-dec: install libheif-examples (Debian, Ubuntu) or libheif (Fedora, Arch)";
const RAW_NEEDS: &str = "RAW photos need dcraw: install the dcraw package";
const VIDEO_NEEDS: &str = "Videos need ffmpeg: install the ffmpeg package";

pub fn open(path: &Path, max_edge: Option<u32>) -> Result<DynamicImage, String> {
    if RAW_EXTENSIONS.contains(&ext(path).as_str()) {
        // -c: to standard output, -T: as TIFF, -w: the camera's white balance; -h: half size, plenty for a bounded copy.
        let mut args: Vec<&std::ffi::OsStr> = ["-c", "-T", "-w"].iter().map(|a| a.as_ref()).collect();
        if max_edge.is_some() {
            args.push("-h".as_ref());
        }
        args.push(path.as_os_str());
        return decoded(&run("dcraw", &args, RAW_NEEDS)?).map(|i| bounded(i, max_edge));
    }
    // heif-dec writes a file (rotated upright as the HEIF says); a private one in the temp folder, removed after.
    static N: AtomicU64 = AtomicU64::new(0);
    let out = std::env::temp_dir().join(format!("opal-heif-{}-{}.png", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let result = run("heif-dec", &[path.as_os_str(), out.as_os_str()], HEIF_NEEDS).and_then(|_| std::fs::read(&out).map_err(|e| e.to_string()));
    let _ = std::fs::remove_file(&out);
    decoded(&result?).map(|i| bounded(i, max_edge))
}

/// Decodes to measure: these tools have no cheap header read.
pub fn dimensions(path: &Path) -> Result<(u32, u32), String> {
    open(path, None).map(|i| (i.width(), i.height()))
}

/// The first frame, upright (ffmpeg applies the rotation a phone stores).
pub fn video_frame(path: &Path, max_edge: Option<u32>) -> Result<DynamicImage, String> {
    let args: Vec<&std::ffi::OsStr> = ["-v", "error", "-i"].iter().map(|a| a.as_ref()).chain([path.as_os_str()]).chain(["-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"].iter().map(|a| a.as_ref())).collect();
    decoded(&run("ffmpeg", &args, VIDEO_NEEDS)?).map(|i| bounded(i, max_edge))
}

pub fn video_size(path: &Path) -> Result<(u32, u32), String> {
    video_frame(path, None).map(|i| (i.width(), i.height()))
}
