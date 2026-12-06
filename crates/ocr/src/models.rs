//! Locate the ocrs models, downloading them into the OS cache directory on
//! first run.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};

const BASE_URL: &str = "https://ocrs-models.s3-accelerate.amazonaws.com";
const DETECTION: &str = "text-detection.onnx";
const RECOGNITION: &str = "text-recognition.onnx";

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
    for (name, path) in [(DETECTION, &paths.detection), (RECOGNITION, &paths.recognition)] {
        if !path.exists() {
            download(&format!("{BASE_URL}/{name}"), path)?;
        }
    }
    Ok(paths)
}

fn download(url: &str, dest: &Path) -> Result<()> {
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
            .build(),
    );
    let mut resp = agent.get(url).call().with_context(|| format!("downloading {url}"))?;
    let mut body = resp.body_mut().with_config().limit(200 * 1024 * 1024).reader();

    // Write to a temp file and rename, so an interrupted download is never
    // mistaken for a complete model.
    let tmp = dest.with_extension("part");
    let mut file = fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0usize;
    loop {
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        total += n;
    }
    file.sync_all()?;
    drop(file);
    if total < 1024 {
        let _ = fs::remove_file(&tmp);
        bail!("download of {url} was truncated ({total} bytes)");
    }
    fs::rename(&tmp, dest)?;
    tracing::info!("downloaded {} ({:.1} MB)", dest.display(), total as f64 / 1e6);
    Ok(())
}
