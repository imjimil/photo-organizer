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
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}\n{}", std::backtrace::Backtrace::force_capture());
        default(info);
    }));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Opal started");
    Some(guard)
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
    fn tail_reads_last_lines_of_newest_log() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("opal.log.2026-11-29"), "old\n").unwrap();
        std::fs::write(dir.path().join("opal.log.2026-11-30"), "a\nb\nc\n").unwrap();
        assert_eq!(tail(dir.path(), 2), "b\nc");
    }
}
