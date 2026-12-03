//! Downloads of large pinned files (models, the local AI engine): streamed to
//! disk, checked against a SHA-256 before they are used, never half written.

use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A file to download, and the hash it must have.
#[derive(Clone, Copy, Debug)]
pub struct Pinned {
    pub url: &'static str,
    pub sha256: &'static str,
    /// Expected size in bytes, for progress before the server says.
    pub size: u64,
}

/// Where a verified file records its hash, so a 2.5 GB file is not hashed
/// again at every start.
fn marker(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".sha256");
    path.with_file_name(name)
}

/// Whether `path` is the pinned file, already downloaded and checked.
pub fn is_present(path: &Path, pinned: &Pinned) -> bool {
    let size_matches = std::fs::metadata(path).is_ok_and(|m| m.len() == pinned.size);
    size_matches
        && std::fs::read_to_string(marker(path)).is_ok_and(|hash| hash.trim() == pinned.sha256)
}

/// The SHA-256 of a file, read in pieces.
pub fn sha256_of(path: &Path) -> Result<String> {
    let mut file =
        std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// The user stopped the download; what arrived is kept for next time.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the download was cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// Downloads `pinned` to `path` unless it is already there. The bytes go to
/// `path.part` while they are hashed; the file takes its real name only when
/// the hash matches. `progress` receives (bytes so far, total) and returns
/// whether to go on; stopping keeps `path.part` and fails with [`Cancelled`].
pub async fn fetch(
    pinned: &Pinned,
    path: &Path,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> Result<()> {
    if is_present(path, pinned) {
        let _ = progress(pinned.size, pinned.size);
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        // No total timeout: a slow connection may need an hour for 2.5 GB.
        // A stalled one is cut by the read timeout.
        .read_timeout(Duration::from_secs(60))
        .build()?;
    let partial = path.with_extension("part");
    // A download cut short resumes where it stopped: what is already on disk
    // is hashed again, and only the rest is asked for.
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let already = std::fs::metadata(&partial).map_or(0, |m| m.len());
    if already > 0 && already < pinned.size {
        let mut existing = std::fs::File::open(&partial)?;
        let mut buffer = vec![0u8; 1 << 20];
        loop {
            let read = existing.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        done = already;
    }
    let mut request = client.get(pinned.url);
    if done > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={done}-"));
    }
    let response = request
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .with_context(|| format!("downloading {}", pinned.url))?;
    let resumed = done > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    if !resumed {
        // The server sent the whole file: start over.
        hasher = Sha256::new();
        done = 0;
    }
    let total = pinned.size;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(&partial)
        .with_context(|| format!("opening {}", partial.display()))?;
    if resumed {
        log::info!("Resuming {} at {done} bytes", pinned.url);
    }
    if !progress(done, total) {
        return Err(Cancelled.into());
    }
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.with_context(|| format!("downloading {}", pinned.url))?;
        hasher.update(&chunk);
        file.write_all(&chunk)
            .with_context(|| format!("writing {}", partial.display()))?;
        done += chunk.len() as u64;
        if !progress(done, total) {
            file.sync_all()?;
            return Err(Cancelled.into());
        }
    }
    file.sync_all()?;
    drop(file);
    let got = format!("{:x}", hasher.finalize());
    if got != pinned.sha256 {
        let _ = std::fs::remove_file(&partial);
        bail!(
            "{} did not match its checksum (got {got}); nothing was kept",
            pinned.url
        );
    }
    std::fs::rename(&partial, path).with_context(|| format!("saving {}", path.display()))?;
    std::fs::write(marker(path), pinned.sha256)?;
    Ok(())
}

/// Unpacks a `.zip` or `.tar.gz` archive into `dir`, refusing any entry that
/// would land outside it.
pub fn unpack(archive: &Path, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let name = archive.to_string_lossy();
    if name.ends_with(".zip") {
        let file = std::fs::File::open(archive)?;
        let mut zip = zip::ZipArchive::new(file).context("reading the zip")?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let Some(relative) = entry.enclosed_name() else {
                bail!("the archive has an unsafe path: {}", entry.name());
            };
            let target = dir.join(relative);
            if entry.is_dir() {
                std::fs::create_dir_all(&target)?;
                continue;
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&target)
                .with_context(|| format!("creating {}", target.display()))?;
            std::io::copy(&mut entry, &mut out)?;
        }
        Ok(())
    } else if name.ends_with(".tar.gz") {
        let file = std::fs::File::open(archive)?;
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
        for entry in tar.entries()? {
            let mut entry = entry?;
            // `unpack_in` refuses paths that leave `dir`.
            if !entry.unpack_in(dir)? {
                return Err(anyhow!(
                    "the archive has an unsafe path: {}",
                    entry.path()?.display()
                ));
            }
        }
        Ok(())
    } else {
        bail!("unknown archive type: {name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::sync::{Arc, Mutex};

    /// A one-file HTTP server on loopback. It answers Range requests with
    /// 206 when `ranges` is true, and records each request's Range header.
    fn serve(body: Vec<u8>, ranges: bool) -> (String, Arc<Mutex<Vec<Option<String>>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!("http://{}/file", listener.local_addr().expect("addr"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                let mut range = None;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.to_lowercase().strip_prefix("range: bytes=") {
                        range = Some(value.trim().trim_end_matches('-').to_string());
                    }
                }
                log.lock().expect("log").push(range.clone());
                let from: usize = range
                    .filter(|_| ranges)
                    .and_then(|r| r.parse().ok())
                    .unwrap_or(0);
                let part = &body[from.min(body.len())..];
                let status = if from > 0 {
                    "206 Partial Content"
                } else {
                    "200 OK"
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    part.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(part);
            }
        });
        (url, seen)
    }

    fn pinned_for(url: String, body: &[u8]) -> Pinned {
        Pinned {
            url: Box::leak(url.into_boxed_str()),
            sha256: Box::leak(format!("{:x}", Sha256::digest(body)).into_boxed_str()),
            size: body.len() as u64,
        }
    }

    fn body() -> Vec<u8> {
        (0..300_000u32).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn a_file_downloads_and_is_checked() {
        let body = body();
        let (url, seen) = serve(body.clone(), true);
        let pinned = pinned_for(url, &body);
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.gguf");
        let mut last = (0, 0);
        tauri::async_runtime::block_on(fetch(&pinned, &path, |d, t| {
            last = (d, t);
            true
        }))
        .expect("fetch");
        assert_eq!(std::fs::read(&path).expect("read"), body);
        assert!(is_present(&path, &pinned));
        assert_eq!(last, (pinned.size, pinned.size));
        assert_eq!(*seen.lock().expect("log"), vec![None]);
    }

    #[test]
    fn a_cut_download_resumes_where_it_stopped() {
        let body = body();
        let (url, seen) = serve(body.clone(), true);
        let pinned = pinned_for(url, &body);
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.gguf");
        std::fs::write(path.with_extension("part"), &body[..120_000]).expect("part");
        tauri::async_runtime::block_on(fetch(&pinned, &path, |_, _| true)).expect("fetch");
        assert_eq!(std::fs::read(&path).expect("read"), body);
        assert_eq!(*seen.lock().expect("log"), vec![Some("120000".to_string())]);
    }

    #[test]
    fn a_server_without_ranges_starts_over() {
        let body = body();
        let (url, _) = serve(body.clone(), false);
        let pinned = pinned_for(url, &body);
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.gguf");
        std::fs::write(path.with_extension("part"), &body[..120_000]).expect("part");
        tauri::async_runtime::block_on(fetch(&pinned, &path, |_, _| true)).expect("fetch");
        assert_eq!(std::fs::read(&path).expect("read"), body);
    }

    #[test]
    fn a_cancelled_download_keeps_what_arrived_and_resumes() {
        let body = body();
        let (url, seen) = serve(body.clone(), true);
        let pinned = pinned_for(url, &body);
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.gguf");
        let stopped =
            tauri::async_runtime::block_on(fetch(&pinned, &path, |done, _| done < 50_000));
        let error = stopped.expect_err("cancelled");
        assert!(error.downcast_ref::<Cancelled>().is_some());
        let kept = std::fs::metadata(path.with_extension("part"))
            .expect("part")
            .len();
        assert!(kept >= 50_000 && kept < body.len() as u64, "kept {kept}");
        tauri::async_runtime::block_on(fetch(&pinned, &path, |_, _| true)).expect("resume");
        assert_eq!(std::fs::read(&path).expect("read"), body);
        assert_eq!(seen.lock().expect("log")[1], Some(kept.to_string()));
    }

    #[test]
    fn a_wrong_file_is_not_kept() {
        let body = body();
        let (url, _) = serve(body.clone(), true);
        let mut pinned = pinned_for(url, &body);
        pinned.sha256 = "0000000000000000000000000000000000000000000000000000000000000000";
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.gguf");
        assert!(tauri::async_runtime::block_on(fetch(&pinned, &path, |_, _| true)).is_err());
        assert!(!path.exists());
        assert!(!path.with_extension("part").exists());
    }

    #[test]
    fn a_file_counts_as_present_only_with_its_size_and_marker() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.gguf");
        std::fs::write(&path, b"hello").expect("write");
        let pinned = Pinned {
            url: "https://example.invalid/model.gguf",
            sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
            size: 5,
        };
        assert!(!is_present(&path, &pinned), "no marker yet");
        assert_eq!(sha256_of(&path).expect("hash"), pinned.sha256);
        std::fs::write(marker(&path), pinned.sha256).expect("marker");
        assert!(is_present(&path, &pinned));
        std::fs::write(&path, b"hello!").expect("grow");
        assert!(!is_present(&path, &pinned), "size changed");
    }

    #[test]
    fn a_zip_unpacks_inside_its_folder_only() {
        let dir = tempfile::tempdir().expect("dir");
        let archive = dir.path().join("engine.zip");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).expect("zip"));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("bin/llama-server.exe", options)
                .expect("entry");
            zip.write_all(b"binary").expect("bytes");
            zip.finish().expect("finish");
        }
        let out = dir.path().join("out");
        unpack(&archive, &out).expect("unpack");
        assert_eq!(
            std::fs::read(out.join("bin/llama-server.exe")).expect("read"),
            b"binary"
        );

        let evil = dir.path().join("evil.zip");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&evil).expect("zip"));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("../escaped.txt", options).expect("entry");
            zip.write_all(b"x").expect("bytes");
            zip.finish().expect("finish");
        }
        assert!(unpack(&evil, &dir.path().join("out2")).is_err());
        assert!(!dir.path().join("escaped.txt").exists());
    }

    #[test]
    fn a_tar_gz_unpacks() {
        let dir = tempfile::tempdir().expect("dir");
        let archive = dir.path().join("engine.tar.gz");
        {
            let gz = flate2::write::GzEncoder::new(
                std::fs::File::create(&archive).expect("file"),
                flate2::Compression::fast(),
            );
            let mut tar = tar::Builder::new(gz);
            let mut header = tar::Header::new_gnu();
            header.set_size(6);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, "build/bin/llama-server", &b"binary"[..])
                .expect("append");
            tar.into_inner().expect("tar").finish().expect("gz");
        }
        let out = dir.path().join("out");
        unpack(&archive, &out).expect("unpack");
        assert!(out.join("build/bin/llama-server").exists());
    }
}
