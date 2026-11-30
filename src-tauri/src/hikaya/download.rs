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

/// Downloads `pinned` to `path` unless it is already there. The bytes go to
/// `path.part` while they are hashed; the file takes its real name only when
/// the hash matches. `progress` receives (bytes so far, total).
pub async fn fetch(pinned: &Pinned, path: &Path, mut progress: impl FnMut(u64, u64)) -> Result<()> {
    if is_present(path, pinned) {
        progress(pinned.size, pinned.size);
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
    let response = client
        .get(pinned.url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .with_context(|| format!("downloading {}", pinned.url))?;
    let total = response.content_length().unwrap_or(pinned.size);
    let partial = path.with_extension("part");
    let mut file = std::fs::File::create(&partial)
        .with_context(|| format!("creating {}", partial.display()))?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.with_context(|| format!("downloading {}", pinned.url))?;
        hasher.update(&chunk);
        file.write_all(&chunk)
            .with_context(|| format!("writing {}", partial.display()))?;
        done += chunk.len() as u64;
        progress(done, total);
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
