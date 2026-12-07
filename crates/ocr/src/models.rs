//! Locate the ocrs models, downloading them into the OS cache directory on
//! first run.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};

const BASE_URL: &str = "https://ocrs-models.s3-accelerate.amazonaws.com";
const DETECTION: &str = "text-detection.onnx";
const RECOGNITION: &str = "text-recognition.onnx";

/// SHA-256 of the published models. A download that doesn't match (a
/// tampered or corrupted file, or the files changing upstream) is rejected
/// rather than parsed. Update these together with the ocrs version.
const DETECTION_SHA256: &str = "a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe";
const RECOGNITION_SHA256: &str = "86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5";

/// Both models together are about 12 MB; anything far larger is not them.
const MAX_MODEL_BYTES: u64 = 64 * 1024 * 1024;

pub struct ModelPaths {
    pub detection: PathBuf,
    pub recognition: PathBuf,
}

/// `$SNIP_MODEL_DIR`, or the per-user cache directory:
/// macOS `~/Library/Caches/dev.snipr.Snipr/models`,
/// Linux `~/.cache/snipr/models`, Windows `%LOCALAPPDATA%\snipr\Snipr\cache\models`.
pub fn model_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("SNIP_MODEL_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let dirs = directories::ProjectDirs::from("dev", "snipr", "Snipr")
        .context("could not determine the user's cache directory")?;
    Ok(dirs.cache_dir().join("models"))
}

/// Make sure both models exist in `dir`, downloading any that are missing.
pub fn ensure_models(dir: &Path) -> Result<ModelPaths> {
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let paths = ModelPaths { detection: dir.join(DETECTION), recognition: dir.join(RECOGNITION) };
    for (name, sha, path) in [
        (DETECTION, DETECTION_SHA256, &paths.detection),
        (RECOGNITION, RECOGNITION_SHA256, &paths.recognition),
    ] {
        if !path.exists() {
            download(&format!("{BASE_URL}/{name}"), sha, path)?;
        }
    }
    Ok(paths)
}

fn download(url: &str, expected_sha256: &str, dest: &Path) -> Result<()> {
    tracing::info!("downloading OCR model {url} -> {}", dest.display());
    eprintln!("Downloading OCR model {} (first run only)...", dest.file_name().unwrap().to_string_lossy());

    // ring is deprecated only for lacking post-quantum key exchange, which a
    // download of public model files doesn't need; it avoids aws-lc's cmake/C
    // build and keeps the binary smaller.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let agent = ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::Rustls)
                    .unversioned_rustls_crypto_provider(provider)
                    .build(),
            )
            // Don't hang model loading forever on a stalled connection.
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_global(Some(Duration::from_secs(15 * 60)))
            .build(),
    );
    let mut resp = agent.get(url).call().with_context(|| format!("downloading {url}"))?;
    let mut body = resp.body_mut().with_config().limit(MAX_MODEL_BYTES).reader();

    // Write to a temp file and rename, so an interrupted download is never
    // mistaken for a complete model.
    let tmp = dest.with_extension("part");
    let mut file = fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0usize;
    let mut sha = ring::digest::Context::new(&ring::digest::SHA256);
    let copied = (|| -> Result<()> {
        loop {
            let n = body.read(&mut buf)?;
            if n == 0 {
                break;
            }
            sha.update(&buf[..n]);
            file.write_all(&buf[..n])?;
            total += n;
        }
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    let checked = copied.and_then(|()| {
        let got = hex(sha.finish().as_ref());
        if got != expected_sha256 {
            bail!(
                "the file doesn't match its expected SHA-256 \
                 (got {got}, expected {expected_sha256}), so it wasn't used"
            );
        }
        Ok(())
    });
    if let Err(e) = checked {
        let _ = fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("downloading {url}"));
    }
    fs::rename(&tmp, dest)?;
    tracing::info!("downloaded {} ({:.1} MB)", dest.display(), total as f64 / 1e6);
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn hex_digest() {
        let d = ring::digest::digest(&ring::digest::SHA256, b"abc");
        assert_eq!(
            super::hex(d.as_ref()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
