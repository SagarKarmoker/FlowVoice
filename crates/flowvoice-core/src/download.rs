//! Fetching one model file: `curl` for the download, `gzip` for the decompression.
//!
//! Kept apart from [`crate::store`] so the scheduling logic there can be tested with a fake downloader, and this
//! file stays the only place that spawns processes. Excluded from the coverage gate (see `docs/testing.md`).

use std::path::Path;
use std::process::{Command, Stdio};

use crate::store::Asset;

/// Download `asset` (gzipped on Hugging Face) and leave the decompressed file in `dir`.
pub fn fetch(asset: &Asset, dir: &Path) -> Result<(), String> {
    let gz = dir.join(format!("{}.part.gz", asset.file));
    let dst = dir.join(asset.file);
    let url = asset.url();

    // curl keeps its own progress on stderr, so a slow link shows something.
    let status = Command::new("curl")
        .args(["-L", "--fail", "--progress-bar", "-o"])
        .arg(&gz)
        .arg(&url)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("cannot run curl (needed to download models): {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&gz);
        return Err(format!("download failed: {url}"));
    }

    let out = std::fs::File::create(&dst).map_err(|e| format!("cannot write {}: {e}", dst.display()))?;
    let status = Command::new("gzip")
        .args(["-dc"])
        .arg(&gz)
        .stdout(out)
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("cannot run gzip: {e}"))?;
    let _ = std::fs::remove_file(&gz);
    if !status.success() {
        let _ = std::fs::remove_file(&dst);
        return Err(format!("gunzip failed for {}", asset.remote));
    }
    Ok(())
}