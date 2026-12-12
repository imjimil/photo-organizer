//! Process-wide compute choices from Settings: whether models may use the GPU / Neural Engine, and how much of
//! the machine indexing may take. Read when a model loads or a job starts, so a change applies to the next load.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// How much of the machine indexing may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    /// About a quarter of the cores: quiet fans, slowest.
    Gentle,
    /// About half the cores (default).
    Balanced,
    /// Every core.
    Full,
}

impl Speed {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "gentle" => Some(Self::Gentle),
            "balanced" => Some(Self::Balanced),
            "full" => Some(Self::Full),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gentle => "gentle",
            Self::Balanced => "balanced",
            Self::Full => "full",
        }
    }
}

static ACCELERATE: AtomicBool = AtomicBool::new(false);
static SPEED: AtomicU8 = AtomicU8::new(1);
static CACHE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn set_accelerate(on: bool) {
    ACCELERATE.store(on, Ordering::SeqCst);
}

/// GPU for model inference: the setting where there is an accelerator to offer, or `OPAL_EP=accel` (measurement
/// runs, which can still try Core ML on the Mac).
pub fn accelerate() -> bool {
    (ACCELERATE.load(Ordering::SeqCst) && accelerator().is_some()) || std::env::var("OPAL_EP").is_ok_and(|v| v == "accel")
}

pub fn set_speed(s: Speed) {
    SPEED.store(s as u8, Ordering::SeqCst);
}

pub fn speed() -> Speed {
    match SPEED.load(Ordering::SeqCst) {
        0 => Speed::Gentle,
        2 => Speed::Full,
        _ => Speed::Balanced,
    }
}

/// Where accelerators keep compiled models between runs (Core ML compiles to a temp folder otherwise, which
/// leaks hundreds of MB whenever the app is killed mid-session).
pub fn set_cache_dir(dir: PathBuf) {
    *CACHE_DIR.lock().unwrap_or_else(|p| p.into_inner()) = Some(dir);
}

pub fn cache_dir() -> Option<PathBuf> {
    CACHE_DIR.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Logical cores.
pub fn cores() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

fn share(speed: Speed, cores: usize) -> usize {
    match speed {
        Speed::Gentle => (cores / 4).max(1),
        Speed::Balanced => (cores / 2).max(2).min(cores),
        Speed::Full => cores,
    }
}

/// Threads one model session may use for a single inference.
pub fn model_threads() -> usize {
    share(speed(), cores())
}

/// Images read (OCR) at once.
pub fn ocr_threads() -> usize {
    match speed() {
        Speed::Gentle => 1,
        Speed::Balanced => 2,
        Speed::Full => 4,
    }
}

/// The accelerator this build can use, by the name people know it by.
pub fn accelerator() -> Option<&'static str> {
    // Not Core ML: with these models it hangs in the Neural Engine compiler or fails every photo, and gains
    // nothing measurable (eval/indexing-speed.md). The Mac runs them on its CPU cores.
    if cfg!(windows) {
        Some("DirectML")
    } else {
        None
    }
}

/// The scan pool and the thread count it was built with.
type SizedPool = Option<(usize, Arc<rayon::ThreadPool>)>;

/// Runs `f` (parallel scanning, thumbnails) on a pool sized for the current speed.
pub fn install<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    static POOL: OnceLock<Mutex<SizedPool>> = OnceLock::new();
    let n = share(speed(), cores());
    let pool = {
        let mut slot = POOL.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|p| p.into_inner());
        match slot.as_ref() {
            Some((size, pool)) if *size == n => pool.clone(),
            _ => match rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("opal-scan-{i}")).build() {
                Ok(pool) => {
                    let pool = Arc::new(pool);
                    *slot = Some((n, pool.clone()));
                    pool
                }
                Err(_) => return f(), // the global pool still works
            },
        }
    };
    pool.install(f)
}

/// While indexing on Windows, the whole process (model and OCR threads included) drops to below-normal priority
/// so the PC stays responsive; the UI runs in WebView2's own processes and is unaffected. macOS lowers the
/// indexing thread's QoS instead.
pub fn background(on: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS};
        let class = if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
        if let Err(e) = unsafe { SetPriorityClass(GetCurrentProcess(), class) } {
            tracing::warn!("could not change process priority: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = on;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_round_trips() {
        for s in [Speed::Gentle, Speed::Balanced, Speed::Full] {
            assert_eq!(Speed::parse(s.as_str()), Some(s));
        }
        assert_eq!(Speed::parse("turbo"), None);
    }

    #[test]
    fn shares_scale_with_cores_and_never_hit_zero() {
        assert_eq!(share(Speed::Gentle, 1), 1);
        assert_eq!(share(Speed::Balanced, 1), 1);
        assert_eq!(share(Speed::Gentle, 16), 4);
        assert_eq!(share(Speed::Balanced, 16), 8);
        assert_eq!(share(Speed::Full, 16), 16);
        assert_eq!(share(Speed::Balanced, 2), 2);
    }
}

#[cfg(test)]
mod accel_tests {
    /// Core ML hangs in the Neural Engine compiler or fails every photo with these models (eval/indexing-speed.md),
    /// so the Mac doesn't offer it, and an "on" saved by an earlier version doesn't apply.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_mac_has_no_accelerator_to_offer() {
        assert_eq!(super::accelerator(), None);
        super::set_accelerate(true);
        assert!(!super::accelerate() || std::env::var("OPAL_EP").is_ok_and(|v| v == "accel"));
        super::set_accelerate(false);
    }
}
