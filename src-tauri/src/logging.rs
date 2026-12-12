//! Rolling log files in the app's log folder, panic logging, and diagnostics text for bug reports.
use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;

const PREFIX: &str = "opal.log";
const KEEP_DAYS: usize = 7;

/// Daily `opal.log.<date>` files in `dir`, 7 kept. Level `info` (ONNX Runtime `warn`) unless `OPAL_LOG` says otherwise
/// (e.g. `OPAL_LOG=debug`). Panics are logged with a backtrace. Keep the guard alive for the app's lifetime.
pub fn init(dir: &Path) -> Option<WorkerGuard> {
    std::fs::create_dir_all(dir).ok()?; // first launch: the appender prunes old files before creating any
    let appender = RollingFileAppender::builder().rotation(Rotation::DAILY).filename_prefix(PREFIX).max_log_files(KEEP_DAYS).build(dir).ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_env("OPAL_LOG").unwrap_or_else(|_| EnvFilter::new("info,ort=warn"));
    tracing_subscriber::fmt().with_env_filter(filter).with_writer(writer).with_ansi(false).try_init().ok()?;
    let default = std::panic::take_hook();
    let crash_dir = dir.to_path_buf();
    std::panic::set_hook(Box::new(move |info| {
        let text = format!("Opal {} panicked: {info}\n{}", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        tracing::error!("{text}");
        record_crash(&crash_dir, &text);
        default(info);
    }));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Opal started");
    Some(guard)
}

const CRASH: &str = "last-crash.txt";

/// Keeps a panic for the next launch, which offers to copy it into a report. Nothing is sent anywhere.
pub fn record_crash(dir: &Path, text: &str) {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    let _ = std::fs::write(dir.join(CRASH), redact_home(text, &home));
}

/// The last crash, if Opal panicked since it was last forgotten.
pub fn last_crash(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(CRASH)).ok().filter(|t| !t.is_empty())
}

pub fn forget_crash(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(CRASH));
}

/// Replaces the user's home folder with `~` so shared diagnostics do not carry their name.
pub fn redact_home(text: &str, home: &str) -> String {
    if home.is_empty() {
        return text.to_string();
    }
    text.replace(home, "~")
}

/// The last `n` lines of the newest log file, or an empty string.
pub fn tail(dir: &Path, n: usize) -> String {
    let newest = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(PREFIX))
        .max_by_key(|e| e.file_name());
    let text = newest.and_then(|e| std::fs::read_to_string(e.path()).ok()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_home_dir() {
        let text = "scan /Users/ann/Pictures/q.png failed\nmodels in /Users/ann/opal-models";
        assert_eq!(redact_home(text, "/Users/ann"), "scan ~/Pictures/q.png failed\nmodels in ~/opal-models");
        assert_eq!(redact_home("no home here", ""), "no home here");
    }

    #[test]
    fn a_crash_is_kept_for_the_next_launch_then_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(last_crash(dir.path()), None);
        record_crash(dir.path(), "index out of bounds at engine.rs:12");
        assert!(last_crash(dir.path()).unwrap().contains("index out of bounds"));
        forget_crash(dir.path());
        assert_eq!(last_crash(dir.path()), None);
    }

    #[test]
    fn tail_reads_last_lines_of_newest_log() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("opal.log.2026-11-29"), "old\n").unwrap();
        std::fs::write(dir.path().join("opal.log.2026-11-30"), "a\nb\nc\n").unwrap();
        assert_eq!(tail(dir.path(), 2), "b\nc");
    }
}
