//! Wayland: screenshot through the xdg-desktop-portal.

use anyhow::{bail, Context, Result};
use ashpd::desktop::screenshot::Screenshot as PortalScreenshot;

use crate::{Screenshot, Target};

pub fn capture_portal() -> Result<Screenshot> {
    let t = std::time::Instant::now();
    let uri = pollster::block_on(async {
        let response =
            PortalScreenshot::request().interactive(false).modal(false).send().await?.response()?;
        Ok::<_, ashpd::Error>(response.uri().as_str().to_owned())
    })
    .context("the screenshot portal request failed (is xdg-desktop-portal running?)")?;

    let path = file_uri_to_path(&uri)?;
    let image = image::open(&path)
        .with_context(|| format!("reading portal screenshot {}", path.display()))?
        .into_rgba8();
    // The portal saved a file on our behalf; don't leave it lying around.
    if let Err(e) = std::fs::remove_file(&path) {
        tracing::debug!("could not remove {}: {e}", path.display());
    }
    tracing::debug!(
        size = ?image.dimensions(),
        elapsed_ms = t.elapsed().as_secs_f64() * 1000.0,
        "portal screenshot"
    );
    Ok(Screenshot { image, target: Target::Desktop })
}

fn file_uri_to_path(uri: &str) -> Result<std::path::PathBuf> {
    let Some(rest) = uri.strip_prefix("file://") else {
        bail!("unexpected screenshot URI: {uri}");
    };
    Ok(percent_decode(rest).into())
}

/// Decode `%XX` escapes. Works on bytes, so a `%` followed by non-ASCII text
/// can't split a UTF-8 character (slicing the `&str` there would panic).
fn percent_decode(s: &str) -> String {
    fn hex(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(hi << 4 | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_file_uris() {
        assert_eq!(
            super::file_uri_to_path("file:///home/me/Pictures/Screenshot%20from%202026.png").unwrap(),
            std::path::PathBuf::from("/home/me/Pictures/Screenshot from 2026.png")
        );
    }

    #[test]
    fn percent_decoding_edge_cases() {
        use super::percent_decode;
        assert_eq!(percent_decode("a%20b%20"), "a b ");
        assert_eq!(percent_decode("caf%C3%A9"), "café");
        // Malformed or truncated escapes are kept as-is, and never panic.
        assert_eq!(percent_decode("%zz%4"), "%zz%4");
        assert_eq!(percent_decode("%é%aé"), "%é%aé");
        assert_eq!(percent_decode("%"), "%");
    }
}
