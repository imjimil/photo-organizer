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

    pub fn url(&self) -> String {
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

/// HTTPS via the OS TLS stack. Honours `from` with a Range request; a server that ignores Range is skipped ahead.
pub struct HttpFetch {
    agent: ureq::Agent,
}

impl Default for HttpFetch {
    fn default() -> Self {
        use ureq::tls::{TlsConfig, TlsProvider};
        let agent = ureq::Agent::config_builder()
            .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).build())
            .user_agent("Opal")
            .build()
            .new_agent();
        Self { agent }
    }
}

impl Fetch for HttpFetch {
    fn get(&self, url: &str, from: u64) -> Result<Box<dyn Read + Send>> {
        let net = |e: ureq::Error| Error::Model(format!("download failed: {e}"));
        let mut req = self.agent.get(url);
        if from > 0 {
            req = req.header("Range", &format!("bytes={from}-"));
        }
        let resp = req.call().map_err(net)?;
        let partial = resp.status().as_u16() == 206;
        let mut reader = resp.into_body().into_reader();
        if from > 0 && !partial {
            std::io::copy(&mut (&mut reader).take(from), &mut std::io::sink())?;
        }
        Ok(Box::new(reader))
    }
}
