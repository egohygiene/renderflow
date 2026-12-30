//! Local input snapshots, executable identity and exclusive result publication.
use super::{path_text, run, strings, ProcessCancellationToken};
use crate::video::handbrake::sha256_file;
use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

// Always inspect close(), including on validation failure and cancellation.
// The only path removed is our privately created staging directory.
pub(super) fn with_stage<T>(
    parent: Option<&Path>,
    cancel: &ProcessCancellationToken,
    action: impl FnOnce(&Path) -> Result<T>,
) -> Result<T> {
    ensure!(!cancel.is_cancelled(), "HEVC staging cancelled");
    let mut builder = tempfile::Builder::new();
    builder.prefix(".renderflow-hevc-");
    let work = match parent {
        Some(dir) => builder.tempdir_in(dir)?,
        None => builder.tempdir()?,
    };
    let result = (|| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(work.path(), fs::Permissions::from_mode(0o700))?;
        }
        let root = work.path().canonicalize()?;
        ensure!(!cancel.is_cancelled(), "HEVC staging cancelled");
        action(&root)
    })();
    match (result, work.close()) {
        (result, Ok(())) => result,
        (Err(cause), Err(cleanup)) => Err(cause.context(format!(
            "HEVC staging cleanup also failed ({cleanup}), inspect before retry"
        ))),
        (Ok(_), Err(cleanup)) => Err(cleanup).context(
            "HEVC staging cleanup failed, inspect the selected output before retry"
        ),
    }
}

pub(super) fn snapshot(source: &Path, target: &Path, cancel: &ProcessCancellationToken) -> Result<()> {
    use std::io::{Read, Write};
    ensure!(!cancel.is_cancelled(), "HEVC snapshot cancelled");
    let mut input = fs::File::open(source)?;
    let meta = input.metadata()?;
    ensure!(meta.is_file() && (1..=1_073_741_824).contains(&meta.len()), "invalid snapshot source");
    let mut output = fs::File::create_new(target)?;
    let mut buffer = vec![0_u8; 128 * 1024];
    let mut copied = 0_u64;
    loop {
        ensure!(!cancel.is_cancelled(), "HEVC snapshot cancelled");
        let count = input.read(&mut buffer)?;
        if count == 0 { break; }
        copied += u64::try_from(count)?;
        ensure!(copied <= meta.len(), "source grew during snapshot");
        output.write_all(&buffer[..count])?;
    }
    ensure!(copied == meta.len(), "source shortened during snapshot");
    Ok(())
}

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
