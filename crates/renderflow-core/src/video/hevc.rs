//! Bounded whole-file HEVC candidate checks for Flow preset v1.
//! A diagnostic always discards its candidate. Only an explicit export can keep a local MP4.
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::Duration};

use crate::process::{ProcessCancellationToken, ProcessExecutor, ProcessNetworkPolicy, ProcessRequest};
use crate::toolchain::ToolRegistry;

mod inspect;
mod local;
mod readiness;
pub use readiness::{probe_encoder, EncoderReadiness};
pub use inspect::{Measurements, Track};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "id", deny_unknown_fields)]
pub enum Preset {
    #[serde(rename = "hevc-software-quality")]
    Software { version: u32, #[serde(default = "default_crf")] crf: u8 },
    #[serde(rename = "hevc-macos-quality")]
    Mac {
        version: u32,
        #[serde(default = "default_quality")]
        quality: u8,
        pixel_format: HardwareFormat,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum HardwareFormat {
    #[serde(rename = "nv12")]
    Nv12,
    #[serde(rename = "p010le")]
    P010Le,
}

const fn default_crf() -> u8 { 22 }
const fn default_quality() -> u8 { 65 }

impl Preset {
    fn output_format(self) -> &'static str {
        match self {
            Self::Mac { pixel_format: HardwareFormat::Nv12, .. } => "yuv420p",
            _ => "yuv420p10le",
        }
    }

    fn encoder(self) -> Result<Vec<String>> {
        match self {
            Self::Software { version: 1, crf } if crf <= 51 => {
                let mut args = strings(&["-c:v", "libx265", "-preset", "slow", "-crf"]);
                args.push(crf.to_string());
                args.extend(strings(&["-pix_fmt", "yuv420p10le", "-x265-params", "log-level=error"]));
                Ok(args)
            }
            Self::Mac { version: 1, quality, pixel_format } if (1..=100).contains(&quality) => {
                let pixel = match pixel_format {
                    HardwareFormat::Nv12 => "nv12",
                    HardwareFormat::P010Le => "p010le",
                };
                let mut args = strings(&["-c:v", "hevc_videotoolbox", "-allow_sw", "0", "-q:v"]);
                args.push(quality.to_string());
                args.extend(strings(&["-pix_fmt", pixel]));
                Ok(args)
            }
            _ => bail!("unsupported HEVC preset version or control value"),
        }
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str().context("expected a UTF-8 path")
}

fn arguments(source: &Path, scratch: &Path, preset: Preset) -> Result<Vec<String>> {
    ensure!(source.is_absolute() && scratch.is_absolute() && source != scratch, "distinct absolute paths required");
    let mut args = strings(&[
        "-nostdin", "-v", "error", "-xerror", "-n", "-protocol_whitelist", "file",
        "-f", "mov", "-i", path_text(source)?, "-map", "0", "-map_metadata", "0",
        "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-fps_mode:v", "passthrough",
    ]);
    args.extend(preset.encoder()?);
    args.extend(strings(&[
        "-tag:v", "hvc1", "-c:a", "copy", "-c:s", "copy", "-max_muxing_queue_size",
        "1024", "-movflags", "+faststart", "-colorspace", "bt709", "-color_primaries",
        "bt709", "-color_trc", "bt709", "-color_range", "tv", "-fs", "1073741824",
        "-f", "mp4", path_text(scratch)?,
    ]));
    Ok(args)
}

fn run(tool: &str, args: Vec<String>, cancel: &ProcessCancellationToken, timeout: u64) -> Result<Vec<u8>> {
    ensure!(!cancel.is_cancelled(), "HEVC check cancelled");
    let request = ProcessRequest::direct(tool.to_owned())
        .args(args)
        .timeout(Duration::from_secs(timeout))
        .capture_limit(16 * 1024 * 1024)
        .cancellation(cancel.clone())
        .network_policy(ProcessNetworkPolicy::Deny)
        .sandbox_profile("renderflow.hevc.whole-file/v1");
    let output = ProcessExecutor::new().execute(request)?;
    output.ensure_success()?;
    ensure!(!output.stdout().truncated() && !output.stderr().truncated(), "truncated provider evidence");
    ensure!(!cancel.is_cancelled(), "HEVC check cancelled");
    Ok(output.stdout().bytes().to_vec())
}

#[derive(Debug, Serialize)]
pub struct CandidateCheck {
    pub schema: &'static str,
    pub preset: Preset,
    pub ffmpeg: String,
    pub ffprobe: String,
    pub ffmpeg_sha256: String,
    pub ffprobe_sha256: String,
    pub source: std::path::PathBuf,
    pub output: Option<std::path::PathBuf>,
    pub checks: [&'static str; 6],
    pub source_sha256: String,
    pub candidate_sha256: String,
    pub argv_sha256: String,
    pub frames: u64,
    pub streams: usize,
    pub decoded_pixel_format: &'static str,
    pub published: bool,
}

/// Exercise one approved route on a local file. The caller supplies no process arguments.
/// Both success and failure discard the candidate. No release or host-wide qualification.
pub fn check_candidate(source: &Path, preset: Preset, cancel: &ProcessCancellationToken) -> Result<CandidateCheck> {
    execute(source, preset, None, cancel).map(|(receipt, _)| receipt)
}

/// Retain one validated MP4 without replacing any existing name. The expected
/// digest must come from the explicitly selected source.
pub fn encode_file(source: &Path, output: &Path, expected: &str, preset: Preset,
                   cancel: &ProcessCancellationToken) -> Result<CandidateCheck> {
    export_checked(source, output, expected, preset, cancel).map(|(receipt, _)| receipt)
}

fn export_checked(source: &Path, output: &Path, expected: &str, preset: Preset,
                  cancel: &ProcessCancellationToken) -> Result<(CandidateCheck, Measurements)> {
    ensure!(expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "expected lowercase source SHA-256");
    execute(source, preset, Some((output, expected)), cancel)
}

/// Opt-in v2 receipt. Each track's vector position is its zero-based stream index.
#[derive(Debug, Serialize)]
pub struct MeasuredExport {
    #[serde(flatten)]
    pub receipt: CandidateCheck,
    pub measurements: Measurements,
    pub encoder: &'static str,
    pub input_pixel_format: &'static str,
    pub host_os: &'static str,
    pub host_arch: &'static str,
    pub fallback: &'static str,
    pub release_qualified: bool,
}

fn detailed(mut receipt: CandidateCheck, measurements: Measurements) -> MeasuredExport {
    receipt.schema = "renderflow.hevc-export/v2";
    let (encoder, input_pixel_format) = readiness::requirements(receipt.preset);
    MeasuredExport {
        receipt, measurements, encoder, input_pixel_format, host_os:std::env::consts::OS,
        host_arch:std::env::consts::ARCH, fallback:"none", release_qualified:false,
    }
}

/// Publish to a new local name through the same validated commit point as v1.
/// Only the report changes. Never re-encode to upgrade existing evidence.
pub fn encode_file_measured(source: &Path, output: &Path, expected: &str, preset: Preset,
                            cancel: &ProcessCancellationToken) -> Result<MeasuredExport> {
    let (receipt, measurements) = export_checked(source, output, expected, preset, cancel)?;
    Ok(detailed(receipt, measurements))
}

struct Tools {
    ffmpeg: String,
    ffprobe: String,
    ffmpeg_sha256: String,
    ffprobe_sha256: String,
    encoder_version: String,
    probe_version: String,
}

fn select_tools(cancel: &ProcessCancellationToken) -> Result<Tools> {
    let tools = ToolRegistry::builtins().assess_ids_current(["tool.ffmpeg", "tool.ffprobe"]);
    let tool = |id: &str| -> Result<(String, String)> {
        let item = tools.get(id).context("missing video tool registry entry")?;
        ensure!(item.is_available(), "{id} unavailable");
        Ok((item.selected_executable.clone().context("missing executable")?,
            item.version_line.clone().context("missing tool version")?))
    };
    let (ffmpeg, encoder_version) = tool("tool.ffmpeg")?;
    let (ffprobe, probe_version) = tool("tool.ffprobe")?;
    let (ffmpeg, ffmpeg_sha256) = local::executable(&ffmpeg, &encoder_version, cancel)?;
    let (ffprobe, ffprobe_sha256) = local::executable(&ffprobe, &probe_version, cancel)?;
    Ok(Tools { ffmpeg, ffprobe, ffmpeg_sha256, ffprobe_sha256, encoder_version, probe_version })
}

fn execute(source: &Path, preset: Preset, export: Option<(&Path, &str)>,
           cancel: &ProcessCancellationToken) -> Result<(CandidateCheck, Measurements)> {
    ensure!(!cancel.is_cancelled(), "HEVC check cancelled");
    let encoder = preset.encoder()?;
    if matches!(preset, Preset::Mac { .. }) && !cfg!(target_os = "macos") {
        bail!("VideoToolbox unavailable on this host, no fallback selected");
    }
    ensure!(source.is_absolute() && fs::canonicalize(source)? == source, "canonical source required");
    ensure!(source.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("mp4")), "MP4 required");
    inspect::container(source, false)?;
    let original = local::regular_digest(source)?;
    let work = if let Some((output, expected)) = export {
        ensure!(original == expected, "source differs from approved digest");
        tempfile::tempdir_in(local::destination(output)?)?
    } else {
        tempfile::tempdir()?
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(work.path(), fs::Permissions::from_mode(0o700))?;
    }
    let snapshot = work.path().join("source.mp4");
    fs::copy(source, &snapshot)?;
    ensure!(local::regular_digest(&snapshot)? == original, "source changed during snapshot");
    let Tools { ffmpeg, ffprobe, ffmpeg_sha256, ffprobe_sha256, encoder_version, probe_version } =
        select_tools(cancel)?;
    readiness::require_pixel_format(&ffmpeg, preset, cancel)?;
    let before = inspect::probe(&ffprobe, &snapshot, cancel)?;
    inspect::admit(&before, preset, false)?;
    let mut smoke = strings(&["-nostdin", "-v", "error", "-xerror", "-f", "lavfi", "-i",
        "color=size=320x240:rate=24", "-frames:v", "2"]);
    smoke.extend(encoder);
    smoke.extend(strings(&["-f", "null", "-"]));
    run(&ffmpeg, smoke, cancel, 45).context("requested HEVC encoder initialization failed, no fallback")?;

    let candidate = work.path().join("candidate.mp4");
    let args = arguments(&snapshot, &candidate, preset)?;
    let argv_sha256 = crate::evidence::sha256_serialized(&args)?.value;
    run(&ffmpeg, args, cancel, 1800)?;
    inspect::container(&candidate, true)?;
    let before_validation = local::regular_digest(&candidate)?;
    let after = inspect::probe(&ffprobe, &candidate, cancel)?;
    inspect::admit(&after, preset, true)?;
    let (frames, measurements) = inspect::measure(&before, &after)?;
    run(&ffmpeg, strings(&["-v", "error", "-nostdin", "-xerror", "-err_detect", "explode",
        "-protocol_whitelist", "file", "-f", "mov", "-i", path_text(&candidate)?,
        "-map", "0:v", "-map", "0:a?", "-f", "null", "-"]), cancel, 900)?;
    let candidate_sha256 = local::regular_digest(&candidate)?;
    ensure!(candidate_sha256 == before_validation, "candidate changed during validation");
    ensure!(local::regular_digest(Path::new(&ffmpeg))? == ffmpeg_sha256
        && local::regular_digest(Path::new(&ffprobe))? == ffprobe_sha256, "media tool changed");
    ensure!(local::regular_digest(&snapshot)? == original && local::regular_digest(source)? == original,
        "original or snapshot changed");
    ensure!(!cancel.is_cancelled(), "HEVC check cancelled");
    let output = export.map(|(path, _)| path.to_owned());
    if let Some(path) = &output {
        local::publish(&candidate, path, &candidate_sha256, cancel)?;
    }
    work.close().context("staging cleanup failed, inspect the selected output before retry")?;
    Ok((CandidateCheck {
        schema: if output.is_some() { "renderflow.hevc-export/v1" } else { "renderflow.hevc-candidate-check/v1" },
        preset, ffmpeg: encoder_version, ffmpeg_sha256, ffprobe_sha256,
        source: source.to_owned(), output,
        checks: ["container", "faststart", "hevc_hvc1", "packet_timing", "copied_streams", "decode"],
        ffprobe: probe_version, source_sha256: original, candidate_sha256, argv_sha256,
        frames, streams: before.streams.len(), decoded_pixel_format: preset.output_format(),
        published: export.is_some(),
    }, measurements))
}

#[cfg(test)]
mod tests;
