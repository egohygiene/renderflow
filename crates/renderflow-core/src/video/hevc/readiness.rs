//! A short synthetic initialization check, never a durable host qualification.
use super::{inspect, local, path_text, run, select_tools, strings, HardwareFormat, Preset,
    ProcessCancellationToken, Tools};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct EncoderReadiness {
    schema: &'static str,
    preset: Preset,
    host_os: &'static str,
    host_arch: &'static str,
    encoder: &'static str,
    input_pixel_format: &'static str,
    status: &'static str,
    reason: Option<&'static str>,
    toolchain: Option<ToolEvidence>,
    sample: Option<Sample>,
    fallback: &'static str,
    release_qualified: bool,
    published: bool,
}

#[derive(Debug, Serialize)]
struct ToolEvidence {
    ffmpeg: String,
    ffprobe: String,
    ffmpeg_sha256: String,
    ffprobe_sha256: String,
}

#[derive(Debug, Serialize)]
struct Sample {
    width: u64,
    height: u64,
    frames: u64,
    decoded_pixel_format: &'static str,
    candidate_sha256: String,
}

pub(super) fn requirements(preset: Preset) -> (&'static str, &'static str) {
    match preset {
        Preset::Software { .. } => ("libx265", "yuv420p10le"),
        Preset::Mac { pixel_format:HardwareFormat::Nv12, .. } => ("hevc_videotoolbox", "nv12"),
        Preset::Mac { pixel_format:HardwareFormat::P010Le, .. } => ("hevc_videotoolbox", "p010le"),
    }
}

fn advertises(help: &str, preset: Preset) -> bool {
    let (name, format) = requirements(preset);
    help.lines().any(|line| line.trim_start().strip_prefix("Encoder ")
        .and_then(|rest| rest.split_whitespace().next()) == Some(name))
        && help.lines().filter_map(|line| line.trim_start().strip_prefix("Supported pixel formats:"))
            .any(|list| list.split_whitespace().any(|item| item == format))
}

pub(super) fn require_pixel_format(
    program: &str, preset: Preset, cancel: &ProcessCancellationToken,
) -> Result<()> {
    let name = format!("encoder={}", requirements(preset).0);
    let raw = run(program, strings(&["-nostdin","-hide_banner","-h",&name]), cancel, 15)?;
    ensure!(advertises(std::str::from_utf8(&raw)?, preset),
        "selected HEVC encoder or pixel format not advertised, no fallback");
    Ok(())
}

fn sample(
    tools: &Tools, preset: Preset, file: &Path, cancel: &ProcessCancellationToken,
    reason: &mut Option<&'static str>,
) -> Result<Sample> {
    *reason = Some("encoder_or_format_unavailable");
    require_pixel_format(&tools.ffmpeg, preset, cancel)?;
    *reason = Some("initialization_failed");
    let mut args = strings(&["-nostdin","-v","error","-xerror","-n","-f","lavfi","-i",
        "color=size=320x240:rate=24","-frames:v","2","-vf","scale=320:240"]);
    args.extend(preset.encoder()?);
    args.extend(strings(&["-tag:v","hvc1","-movflags","+faststart","-colorspace","bt709",
        "-color_primaries","bt709","-color_trc","bt709","-color_range","tv",
        "-fs","4194304","-f","mp4",path_text(file)?]));
    run(&tools.ffmpeg, args, cancel, 45)?;
    *reason = Some("sample_validation_failed");
    ensure!(std::fs::symlink_metadata(file)?.len() <= 4_194_304, "oversized sample");
    inspect::container(file, true)?;
    let digest = local::regular_digest(file)?;
    let report = inspect::probe_bounded(&tools.ffprobe, file, cancel, 45)?;
    inspect::admit(&report, preset, true)?;
    ensure!(report.streams.len() == 1, "unexpected sample stream count");
    let stream = &report.streams[0];
    ensure!(stream["width"] == 320 && stream["height"] == 240 && stream["nb_read_frames"] == "2",
        "unexpected sample geometry or frame count");
    run(&tools.ffmpeg, strings(&["-nostdin","-v","error","-xerror","-err_detect","explode",
        "-protocol_whitelist","file","-f","mov","-i",path_text(file)?,
        "-map","0:v","-f","null","-"]), cancel, 45)?;
    ensure!(local::regular_digest(file)? == digest, "sample changed");
    *reason = Some("tool_changed");
    ensure!(local::regular_digest(Path::new(&tools.ffmpeg))? == tools.ffmpeg_sha256
        && local::regular_digest(Path::new(&tools.ffprobe))? == tools.ffprobe_sha256,
        "tool changed during probe");
    Ok(Sample {width:320, height:240, frames:2, decoded_pixel_format:preset.output_format(),
        candidate_sha256:digest})
}

/// Check one exact preset with synthetic frames. An unavailable result remains
/// a successful diagnostic only. Cancellation and cleanup errors propagate.
pub fn probe_encoder(preset: Preset, cancel: &ProcessCancellationToken) -> Result<EncoderReadiness> {
    ensure!(!cancel.is_cancelled(), "HEVC probe cancelled");
    let _ = preset.encoder()?;
    let (encoder, input_pixel_format) = requirements(preset);
    let mut report = EncoderReadiness {
        schema:"renderflow.hevc-readiness/v1", preset, encoder, input_pixel_format,
        host_os:std::env::consts::OS, host_arch:std::env::consts::ARCH,
        status:"unavailable", reason:Some("unsupported_host"), toolchain:None, sample:None,
        fallback:"none", release_qualified:false, published:false,
    };
    if matches!(preset, Preset::Mac { .. }) && !cfg!(target_os = "macos") {
        return Ok(report);
    }
    let Ok(tools) = select_tools(cancel) else {
        ensure!(!cancel.is_cancelled(), "HEVC probe cancelled");
        report.reason = Some("tools_unavailable");
        return Ok(report);
    };
    report.toolchain = Some(ToolEvidence {
        ffmpeg:tools.encoder_version.clone(), ffprobe:tools.probe_version.clone(),
        ffmpeg_sha256:tools.ffmpeg_sha256.clone(), ffprobe_sha256:tools.ffprobe_sha256.clone(),
    });
    let work = tempfile::tempdir()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(work.path(), std::fs::Permissions::from_mode(0o700))?;
    }
    let file = work.path().canonicalize()?.join("check.mp4");
    let observed = sample(&tools, preset, &file, cancel, &mut report.reason);
    work.close()?;
    ensure!(!cancel.is_cancelled(), "HEVC probe cancelled");
    if let Ok(verified) = observed {
        report.sample = Some(verified);
        report.status = "ready";
        report.reason = None;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_requires_exact_encoder_and_pixel_tokens() {
        let sw = Preset::Software { version:1, crf:22 };
        let mac = Preset::Mac { version:1, quality:65, pixel_format:HardwareFormat::P010Le };
        let summary = "Encoder libx265 [HEVC]:\n    Supported pixel formats: yuv420p yuv420p10le\n";
        assert!(advertises(summary, sw));
        assert!(!advertises(summary, mac));
        assert!(!advertises(&summary.replace("10le","12le"), sw));
        assert!(!advertises(&summary.replace("libx265","libx265-alt"), sw));
        assert!(!advertises("Codec not recognized", sw));
    }

    #[test]
    fn cancellation_does_not_become_a_capability_result() {
        let cancel = ProcessCancellationToken::new();
        cancel.cancel();
        assert!(probe_encoder(Preset::Software { version:1, crf:22 }, &cancel).is_err());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn mac_preset_has_no_software_fallback() -> Result<()> {
        let result = probe_encoder(Preset::Mac {version:1, quality:65, pixel_format:HardwareFormat::Nv12},
            &ProcessCancellationToken::new())?;
        assert_eq!(result.reason, Some("unsupported_host"));
        assert!(result.sample.is_none() && result.toolchain.is_none());
        assert_eq!(result.fallback, "none");
        Ok(())
    }
}
