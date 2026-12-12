//! Resumable, checksum-verified model downloads from Hugging Face. The only network traffic Opal makes.
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::library::CancelToken;

/// One file of a model repo, pinned to a revision and hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFile {
    pub repo: &'static str,
    pub rev: &'static str,
    pub path: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

impl ModelFile {
    /// Where the file lives: `<models_dir>/<repo>/<path>` (the layout `models.toml` loaders expect).
    pub fn dest(&self, dir: &Path) -> PathBuf {
        dir.join(self.repo).join(self.path)
    }

    /// A Hugging Face file at its pinned revision; a `rev` that is itself a URL is another host's folder (the
    /// hash still pins the file).
    pub fn url(&self) -> String {
        if self.rev.starts_with("https://") {
            return format!("{}/{}", self.rev, self.path);
        }
        format!("https://huggingface.co/{}/resolve/{}/{}", self.repo, self.rev, self.path)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadProgress {
    pub file: String,
    /// Bytes on disk across all files being fetched (including resumed parts).
    pub done: u64,
    pub total: u64,
}

/// Byte source for a URL starting at `from` (an HTTP Range request in production).
pub trait Fetch: Send + Sync {
    fn get(&self, url: &str, from: u64) -> Result<Box<dyn Read + Send>>;
}

/// Files that are absent or have the wrong size. Hashes are checked only after a download.
pub fn missing<'a>(dir: &Path, files: &'a [ModelFile]) -> Vec<&'a ModelFile> {
    files.iter().filter(|f| fs::metadata(f.dest(dir)).map(|m| m.len() != f.size).unwrap_or(true)).collect()
}

fn part_path(dest: &Path) -> PathBuf {
    let mut p = dest.as_os_str().to_owned();
    p.push(".part");
    PathBuf::from(p)
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hasher.update(&buf[..n]);
    }
}

/// Fetches every missing file into `<file>.part`, resuming from what is already there, verifies its sha256
/// and renames it into place. A cancelled or failed run keeps verified-so-far parts for the next attempt;
/// a checksum mismatch deletes the part so the next attempt starts clean.
pub fn download(dir: &Path, files: &[ModelFile], fetch: &dyn Fetch, cancel: &CancelToken, on_progress: &dyn Fn(DownloadProgress)) -> Result<()> {
    cancel.check()?;
    let todo = missing(dir, files);
    let total: u64 = todo.iter().map(|f| f.size).sum();
    let mut done: u64 = todo.iter().map(|f| fs::metadata(part_path(&f.dest(dir))).map(|m| m.len().min(f.size)).unwrap_or(0)).sum();
    for f in todo {
        cancel.check()?;
        let dest = f.dest(dir);
        let part = part_path(&dest);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if have > f.size {
            fs::remove_file(&part)?;
            done -= f.size;
            have = 0;
        }
        if have < f.size {
            let mut reader = fetch.get(&f.url(), have)?;
            let mut out = OpenOptions::new().create(true).append(true).open(&part)?;
            let mut buf = vec![0u8; 1 << 20];
            loop {
                cancel.check()?;
                let n = reader.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
                done += n as u64;
                on_progress(DownloadProgress { file: f.path.to_string(), done, total });
            }
            out.sync_all()?;
        }
        if sha256_file(&part)? != f.sha256 {
            let _ = fs::remove_file(&part);
            return Err(Error::Model(format!("checksum mismatch for {}/{}; it will be downloaded again", f.repo, f.path)));
        }
        fs::rename(&part, &dest)?;
        on_progress(DownloadProgress { file: f.path.to_string(), done, total });
    }
    Ok(())
}

/// HTTPS via the OS TLS stack, in Range requests of `chunk` bytes. Every request has connect, response and body
/// timeouts, so a stalled connection fails within minutes (and cancel is checked between reads) instead of
/// hanging forever. A server that ignores Range is read from the start and skipped ahead.
pub struct HttpFetch {
    agent: ureq::Agent,
    chunk: u64,
}

const CHUNK: u64 = 32 * 1024 * 1024;

impl Default for HttpFetch {
    fn default() -> Self {
        Self::with_chunk(CHUNK)
    }
}

impl HttpFetch {
    pub fn with_chunk(chunk: u64) -> Self {
        use std::time::Duration;
        use ureq::tls::{TlsConfig, TlsProvider};
        let agent = ureq::Agent::config_builder()
            .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).build())
            .user_agent("Opal")
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            // A 32 MB chunk must arrive within 5 minutes (about 110 KB/s); slower links fail and can resume.
            .timeout_recv_body(Some(Duration::from_secs(300)))
            .build()
            .new_agent();
        Self { agent, chunk: chunk.max(1) }
    }
}

/// `bytes a-b/total` → total.
pub(crate) fn range_total(content_range: &str) -> Option<u64> {
    content_range.rsplit_once('/')?.1.trim().parse().ok()
}

struct ChunkedReader {
    agent: ureq::Agent,
    url: String,
    pos: u64,
    chunk: u64,
    total: Option<u64>,
    /// False once a server ignored Range and sent the whole rest of the file in one body.
    ranged: bool,
    body: Option<Box<dyn Read + Send>>,
}

impl ChunkedReader {
    fn next_body(&mut self) -> std::io::Result<bool> {
        let net = |e: ureq::Error| std::io::Error::other(format!("download failed: {e}"));
        let range = format!("bytes={}-{}", self.pos, self.pos + self.chunk - 1);
        let resp = match self.agent.get(&self.url).header("Range", &range).call() {
            Ok(r) => r,
            Err(ureq::Error::StatusCode(416)) => return Ok(false), // asked past the end
            Err(e) => return Err(net(e)),
        };
        let partial = resp.status().as_u16() == 206;
        if partial {
            self.total = resp.headers().get("content-range").and_then(|v| v.to_str().ok()).and_then(range_total);
        }
        let mut body: Box<dyn Read + Send> = Box::new(resp.into_body().into_reader());
        if !partial {
            self.ranged = false;
            std::io::copy(&mut (&mut body).take(self.pos), &mut std::io::sink())?;
        }
        self.body = Some(body);
        Ok(true)
    }
}

impl Read for ChunkedReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.body.is_none() && (self.total.is_some_and(|t| self.pos >= t) || !self.next_body()?) {
                return Ok(0);
            }
            let n = self.body.as_mut().map(|b| b.read(buf)).transpose()?.unwrap_or(0);
            if n > 0 {
                self.pos += n as u64;
                return Ok(n);
            }
            self.body = None;
            if !self.ranged || self.total.is_none() {
                return Ok(0); // whole-file body finished, or a server that gave no total: stop here
            }
        }
    }
}

impl Fetch for HttpFetch {
    fn get(&self, url: &str, from: u64) -> Result<Box<dyn Read + Send>> {
        Ok(Box::new(ChunkedReader { agent: self.agent.clone(), url: url.to_string(), pos: from, chunk: self.chunk, total: None, ranged: true, body: None }))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn content_range_total() {
        assert_eq!(super::range_total("bytes 0-99/5000"), Some(5000));
        assert_eq!(super::range_total("bytes 0-99/*"), None);
        assert_eq!(super::range_total("garbage"), None);
    }
}
