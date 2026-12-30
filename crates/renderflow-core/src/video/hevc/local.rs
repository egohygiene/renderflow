//! Local input snapshots, executable identity and exclusive result publication.
use super::{path_text, run, strings, ProcessCancellationToken};
use crate::video::handbrake::sha256_file;
use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn regular_digest(path: &Path) -> Result<String> {
    let info = fs::symlink_metadata(path)?;
    ensure!(info.is_file() && (1..=1_073_741_824).contains(&info.len()), "expected bounded regular file");
    Ok(sha256_file(path)?.value)
}

pub(super) fn executable(name: &str, version: &str, cancel: &ProcessCancellationToken) -> Result<(String, String)> {
    let mut file = PathBuf::from(name);
    if !file.is_absolute() {
        ensure!(file.components().count() == 1, "expected a registry executable name");
        if file.extension().is_none() && !std::env::consts::EXE_EXTENSION.is_empty() {
            file.set_extension(std::env::consts::EXE_EXTENSION);
        }
        let search = std::env::var_os("PATH").context("missing PATH")?;
        file = std::env::split_paths(&search)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(&file))
            .find(|path| path.is_file())
            .context("registered media tool not found on an absolute PATH entry")?;
    }
    let file = file.canonicalize()?;
    let digest = regular_digest(&file)?;
    let selected = path_text(&file)?.to_owned();
    let observed = run(&selected, strings(&["-version"]), cancel, 15)?;
    let first = std::str::from_utf8(&observed)?.lines().map(str::trim).find(|line| !line.is_empty());
    ensure!(first == Some(version.trim()) && regular_digest(&file)? == digest,
        "tool differs from registry observation");
    Ok((selected, digest))
}

pub(super) fn destination(path: &Path) -> Result<&Path> {
    let parent = path.parent().context("missing destination directory")?;
    ensure!(path.is_absolute() && parent.is_dir()
        && parent.canonicalize()?.as_os_str() == parent.as_os_str()
        && path.extension().and_then(|ext| ext.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("mp4")),
        "use an absolute MP4 in an existing canonical directory");
    match fs::symlink_metadata(path) {
        Ok(_) => bail!("destination exists, including links"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(parent),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn publish(candidate: &Path, output: &Path, expected: &str, cancel: &ProcessCancellationToken) -> Result<()> {
    destination(output)?;
    ensure!(regular_digest(candidate)? == expected, "candidate changed after validation");
    fs::File::open(candidate)?.sync_all()?;
    ensure!(!cancel.is_cancelled(), "HEVC check cancelled before publication");
    // The exclusive link is the commit point. Never delete an output path on error.
    fs::hard_link(candidate, output).context("exclusive MP4 publication failed")?;
    let observed = regular_digest(output).context("MP4 linked, verify retained output after readback failure")?;
    ensure!(observed == expected, "published MP4 changed, retain for inspection");
    Ok(())
}
