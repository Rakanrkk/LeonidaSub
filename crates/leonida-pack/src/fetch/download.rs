use super::ZipCdEntry;
use crate::{request_error, TempFileGuard};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const WORKERS: usize = 6;
const REPO: &str = "liusihang/Veyra-LocalizationPlus";

#[derive(Deserialize)]
pub(super) struct Manifest {
    version: String,
    chunk: usize,
    archives: Vec<Archive>,
}

#[derive(Deserialize)]
struct Archive {
    asset: String,
    id: u64,
    size: u64,
    entries: BTreeMap<String, Entry>,
    #[serde(skip)]
    redirect: Mutex<Option<String>>,
}

#[derive(Deserialize)]
struct Entry {
    offset: u64,
    method: u16,
    compressed: usize,
    size: u64,
    crc32: u32,
    sha256: Vec<String>,
}

pub(super) struct Target<'a> {
    pub name: &'a str,
    entry: &'a Entry,
    archive: &'a Archive,
}

impl Target<'_> {
    pub fn destination(&self) -> &str {
        match self.name {
            "GameSub/npc/fingerprints.sqlite" => "npc/tracks.sqlite",
            name => name
                .trim_start_matches("GameSub/")
                .trim_start_matches(".distribution/")
                .trim_end_matches(".zst"),
        }
    }

    pub fn zip(&self) -> ZipCdEntry {
        ZipCdEntry {
            name: self.name.to_owned(),
            method: self.entry.method,
            comp_size: self.entry.compressed as u64,
            uncomp_size: self.entry.size,
            crc32: self.entry.crc32,
            lfh_offset: 0,
        }
    }
}

impl Manifest {
    pub fn targets(&self, police: bool) -> impl Iterator<Item = Target<'_>> {
        self.archives
            .iter()
            .flat_map(|archive| {
                archive.entries.iter().map(move |(name, entry)| Target {
                    name,
                    archive,
                    entry,
                })
            })
            .filter(move |target| police || !target.destination().starts_with("police/"))
    }
}

fn cache_dir() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("LeonidaSub").join("downloads"))
}

pub(super) fn finish(manifest: &Manifest, police: bool, to_stderr: bool) {
    if let Some(cache) = cache_dir() {
        let hashes = manifest
            .targets(police)
            .flat_map(|target| &target.entry.sha256);
        if env::var_os("LEONIDASUB_SETUP").is_some() {
            if !to_stderr {
                for hash in hashes {
                    println!("[cache] {hash}");
                }
            }
        } else {
            for hash in hashes {
                let _ = fs::remove_file(cache.join(hash));
            }
            let _ = fs::remove_dir(cache);
        }
    }
}

fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let (guard, mut file) = TempFileGuard::create(path)?;
    file.write_all(bytes)?;
    drop(file);
    fs::rename(&guard.0, path)?;
    Ok(())
}

struct Progress {
    total: usize,
    local: usize,
    received: usize,
    retries: usize,
    start: Instant,
    last: Instant,
    to_stderr: bool,
}

impl Progress {
    fn report(&mut self) {
        let rate = self.received as f64 / self.start.elapsed().as_secs_f64().max(1e-6);
        let line = if env::var_os("LEONIDASUB_SETUP").is_some() {
            format!(
                "[download] {} {} {} {:.0} {}",
                self.received, self.total, self.local, rate, self.retries
            )
        } else {
            const MIB: f64 = 1048576.0;
            format!(
                "[download] {:.1}/{:.1} MiB ({:.1} MiB local), {:.2} MiB/s, {} retries",
                (self.received + self.local) as f64 / MIB,
                self.total as f64 / MIB,
                self.local as f64 / MIB,
                rate / MIB,
                self.retries
            )
        };
        if self.to_stderr {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
        self.last = Instant::now();
    }

    fn record(&mut self, n: usize, local: bool) {
        if local {
            self.local += n;
        } else {
            self.received += n;
        }
        if self.last.elapsed() >= Duration::from_millis(250)
            || self.local + self.received == self.total
        {
            self.report();
        }
    }
}

struct Client {
    agent: ureq::Agent,
    cache: Option<PathBuf>,
    cache_warning: std::sync::Once,
    archives: Option<PathBuf>,
    progress: Mutex<Progress>,
}

struct Part<'a> {
    archive: &'a Archive,
    offset: u64,
    sha: &'a str,
    output: &'a mut [u8],
}

impl Part<'_> {
    fn valid(&self) -> bool {
        self.sha.len() == 64
            && self.sha.is_ascii()
            && Sha256::digest(&*self.output)
                .iter()
                .enumerate()
                .all(|(index, &byte)| {
                    self.sha
                        .get(index * 2..index * 2 + 2)
                        .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                        == Some(byte)
                })
    }

    fn read_file(&mut self, path: &Path, offset: u64, size: u64) -> Result<()> {
        let mut file = fs::File::open(path)?;
        ensure!(file.metadata()?.len() == size, "wrong file size");
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(self.output)?;
        ensure!(self.valid(), "SHA-256 mismatch");
        Ok(())
    }

    fn fetch(&mut self, client: &Client, version: &str) -> Result<()> {
        let cache = client.cache.as_ref().map(|dir| dir.join(self.sha));
        let archive = client
            .archives
            .as_ref()
            .map(|dir| dir.join(&self.archive.asset));
        let len = self.output.len();
        if cache
            .as_ref()
            .is_some_and(|p| self.read_file(p, 0, len as u64).is_ok())
            || archive
                .as_ref()
                .is_some_and(|p| self.read_file(p, self.offset, self.archive.size).is_ok())
        {
            client
                .progress
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .record(len, true);
            return Ok(());
        }
        let direct = format!(
            "https://github.com/{REPO}/releases/download/localizationplus-db-{version}/{}",
            self.archive.asset
        );
        let api = format!(
            "https://api.github.com/repos/{REPO}/releases/assets/{}",
            self.archive.id
        );
        let first = self
            .archive
            .redirect
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| direct.clone());
        self.transfer(client, &[&first, &api, &direct])?;
        if let Some(path) = &cache {
            if let Err(e) = save(path, self.output) {
                client.cache_warning.call_once(|| {
                    eprintln!("Cannot save a verified part in the LeonidaSub download cache. Check free space and write access before retrying. {e}");
                });
            }
        }
        Ok(())
    }

    fn transfer(&mut self, client: &Client, urls: &[&str]) -> Result<()> {
        let mut received = 0;
        for (attempt, url) in urls.iter().enumerate() {
            if attempt > 0 {
                let mut progress = client.progress.lock().unwrap_or_else(|e| e.into_inner());
                progress.retries += 1;
                if progress.retries == 1 || progress.last.elapsed() >= Duration::from_millis(250) {
                    progress.report();
                }
                drop(progress);
                thread::sleep(Duration::from_millis(350 * attempt as u64));
            }
            let result = self.request(client, url, &mut received);
            if result.is_ok() || attempt + 1 == urls.len() {
                return result
                    .with_context(|| format!("{} at byte {}", self.archive.asset, self.offset));
            }
            if received == self.output.len() {
                let mut progress = client.progress.lock().unwrap_or_else(|e| e.into_inner());
                progress.received = progress.received.saturating_sub(received);
                received = 0;
            }
        }
        bail!("no download URLs configured for {}", self.archive.asset)
    }

    fn request(&mut self, client: &Client, url: &str, received: &mut usize) -> Result<()> {
        ensure!(!self.output.is_empty(), "empty download chunk");
        let start = self.offset + *received as u64;
        let end = self
            .offset
            .checked_add(self.output.len() as u64 - 1)
            .context("download range overflow")?;
        let response = client
            .agent
            .get(url)
            .set("Accept", "application/octet-stream")
            .set("Accept-Encoding", "identity")
            .set("Range", &format!("bytes={start}-{end}"))
            .call()
            .map_err(request_error)?;
        validate_range(&response, start, end, self.archive.size)?;
        let redirect = response.get_url().to_owned();
        let mut reader = response.into_reader();
        while *received < self.output.len() {
            let count = reader.read(&mut self.output[*received..])?;
            ensure!(count > 0, "truncated range");
            *received += count;
            client
                .progress
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .record(count, false);
        }
        ensure!(reader.read(&mut [0])? == 0, "oversized range");
        ensure!(self.valid(), "SHA-256 mismatch");
        *self
            .archive
            .redirect
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(redirect);
        Ok(())
    }
}

#[cfg(test)]
mod tests;

fn validate_range(response: &ureq::Response, start: u64, end: u64, total: u64) -> Result<()> {
    ensure!(
        response.status() == 206
            && response.header("Content-Range")
                == Some(format!("bytes {start}-{end}/{total}").as_str()),
        "expected bytes {start}-{end}/{total}, got HTTP {}",
        response.status()
    );
    Ok(())
}

pub(super) fn fetch(
    manifest: &Manifest,
    targets: &[Target<'_>],
    to_stderr: bool,
) -> Result<Vec<Vec<u8>>> {
    let mut data = targets
        .iter()
        .map(|t| vec![0; t.entry.compressed])
        .collect::<Vec<_>>();
    if data.is_empty() {
        return Ok(data);
    }
    let now = Instant::now();
    let client = Client {
        agent: ureq::AgentBuilder::new()
            .https_only(true)
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(25))
            .user_agent(concat!("LeonidaSub-Pack/", env!("CARGO_PKG_VERSION")))
            .build(),
        cache: cache_dir(),
        cache_warning: std::sync::Once::new(),
        archives: env::var_os("LEONIDASUB_ARCHIVES")
            .map(PathBuf::from)
            .or_else(|| env::current_exe().ok()?.parent().map(Path::to_owned)),
        progress: Mutex::new(Progress {
            total: data.iter().map(Vec::len).sum(),
            local: 0,
            received: 0,
            retries: 0,
            start: now,
            last: now,
            to_stderr,
        }),
    };
    client
        .progress
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .report();
    let mut parts = Vec::new();
    for (target, bytes) in targets.iter().zip(&mut data) {
        let entry = target.entry;
        ensure!(
            entry.sha256.len() == entry.compressed.div_ceil(manifest.chunk),
            "invalid chunk manifest"
        );
        for (index, output) in bytes.chunks_mut(manifest.chunk).enumerate() {
            parts.push((
                index,
                Part {
                    archive: target.archive,
                    offset: entry.offset + (index * manifest.chunk) as u64,
                    sha: &entry.sha256[index],
                    output,
                },
            ));
        }
    }
    parts.sort_by_key(|(index, _)| *index);
    let count = WORKERS.min(parts.len());
    let queue = Mutex::new(parts.into_iter());
    thread::scope(|scope| {
        let jobs = (0..count)
            .map(|_| {
                scope.spawn(|| -> Result<()> {
                    loop {
                        let part = queue.lock().unwrap_or_else(|e| e.into_inner()).next();
                        let Some((_, mut part)) = part else {
                            return Ok(());
                        };
                        if let Err(error) = part.fetch(&client, &manifest.version) {
                            *queue.lock().unwrap_or_else(|e| e.into_inner()) =
                                Vec::new().into_iter();
                            return Err(error);
                        }
                    }
                })
            })
            .collect::<Vec<_>>();
        for job in jobs {
            job.join().ok().context("download thread failed")??;
        }
        Ok::<_, anyhow::Error>(())
    })?;
    Ok(data)
}
