use anyhow::Result;

use crate::sdk::{CancellationToken, ProgressEvent, ProgressReporter};
use crate::video::{
    execute_handbrake_with_progress, plan_handbrake, HandBrakeCapabilityContract, HandBrakeLimits,
    HandBrakePreset, HandBrakeTransformRequest,
};

pub fn run_capabilities(format: &str) -> Result<()> {
    emit(&HandBrakeCapabilityContract::builtin(), format)
}

pub fn run_plan(
    input: &str,
    output: &str,
    preset: HandBrakePreset,
    limits: HandBrakeLimits,
    format: &str,
) -> Result<()> {
    let request = HandBrakeTransformRequest::new(input, output, preset).with_limits(limits);
    emit(&plan_handbrake(&request)?, format)
}

pub fn run_transcode(
    input: &str,
    output: &str,
    preset: HandBrakePreset,
    limits: HandBrakeLimits,
    format: &str,
) -> Result<()> {
    let cancellation = CancellationToken::new();
    let signal = cancellation.clone();
    ctrlc::set_handler(move || signal.cancel())?;
    let request = HandBrakeTransformRequest::new(input, output, preset).with_limits(limits);
    let reporter = CliVideoProgress;
    let report = execute_handbrake_with_progress(&request, &cancellation, Some(&reporter))?;
    emit(&report, format)
}

fn hevc_preset(raw: &str) -> Result<crate::video::hevc::Preset> {
    anyhow::ensure!(raw.len() <= 1024, "HEVC preset exceeds 1024 bytes");
    Ok(serde_json::from_str(raw)?)
}

// A supervising caller can keep a private, empty pipe open while the CLI
// works. EOF, a read failure or any byte revokes that caller's lifetime.
// Never parse commands from stdin or pass it on to the media processes.
fn watch_hevc_parent(
    mut reader: impl std::io::Read + Send + 'static,
    token: crate::process::ProcessCancellationToken,
) -> Result<std::thread::JoinHandle<()>> {
    Ok(std::thread::Builder::new()
        .name("hevc-parent".into())
        .spawn(move || {
            let mut byte = [0_u8; 1];
            loop {
                match reader.read(&mut byte) {
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    _ => break,
                }
            }
            token.cancel();
        })?)
}

fn hevc_cancellation() -> Result<crate::process::ProcessCancellationToken> {
    let token = crate::process::ProcessCancellationToken::new();
    let signal = token.clone();
    ctrlc::set_handler(move || signal.cancel())?;
    if let Some(mode) = std::env::var_os("RENDERFLOW_HEVC_PARENT_PIPE") {
        use std::io::IsTerminal;
        let input = std::io::stdin();
        anyhow::ensure!(mode == "1" && !input.is_terminal(), "expected a private HEVC parent pipe");
        // Deliberately detached. A successful CLI exits while its parent
        // still holds the writer. Joining here would deadlock both ends.
        drop(watch_hevc_parent(input, token.clone())?);
    }
    Ok(token)
}

pub fn encode_hevc(input: &str, output: &str, expected: &str, preset_json: &str, format: &str) -> Result<()> {
    encode_hevc_version(input, output, expected, preset_json, format, "1")
}

pub fn encode_hevc_version(input: &str, output: &str, expected: &str, preset_json: &str,
                           format: &str, receipt_version: &str) -> Result<()> {
    anyhow::ensure!(matches!(receipt_version, "1" | "2"), "unsupported HEVC receipt version");
    anyhow::ensure!(format == "json", "HEVC exports require JSON");
    let preset = hevc_preset(preset_json)?;
    let token = hevc_cancellation()?;
    if receipt_version == "2" {
        let result = crate::video::hevc::encode_file_measured(
            std::path::Path::new(input), std::path::Path::new(output), expected, preset, &token,
        )?;
        return emit(&result, format);
    }
    let result = crate::video::hevc::encode_file(
        std::path::Path::new(input), std::path::Path::new(output), expected, preset, &token,
    )?;
    emit(&result, format)
}

pub fn probe_hevc(preset_json: &str, format: &str) -> Result<()> {
    anyhow::ensure!(format == "json", "HEVC readiness requires JSON");
    let preset = hevc_preset(preset_json)?;
    let token = hevc_cancellation()?;
    emit(&crate::video::hevc::probe_encoder(preset, &token)?, format)
}

pub fn check_hevc(input: &str, preset_json: &str, format: &str) -> Result<()> {
    anyhow::ensure!(format == "json", "HEVC diagnostics require JSON");
    let preset = hevc_preset(preset_json)?;
    let token = hevc_cancellation()?;
    let result = crate::video::hevc::check_candidate(std::path::Path::new(input), preset, &token)?;
    emit(&result, format)
}

#[cfg(test)]
mod hevc_arguments {
    use super::{hevc_preset, watch_hevc_parent};
    use crate::process::ProcessCancellationToken;

    #[test]
    fn eof_or_unexpected_data_cancels_the_cli_operation() -> anyhow::Result<()> {
        for bytes in [Vec::new(), vec![1_u8]] {
            let token = ProcessCancellationToken::new();
            let worker = watch_hevc_parent(std::io::Cursor::new(bytes), token.clone())?;
            worker.join().expect("monitor completed");
            assert!(token.is_cancelled());
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn parent_pipe_lifetime_controls_the_operation() -> anyhow::Result<()> {
        let token = ProcessCancellationToken::new();
        let (reader, writer) = std::os::unix::net::UnixStream::pair()?;
        let worker = watch_hevc_parent(reader, token.clone())?;
        assert!(!token.is_cancelled());
        drop(writer);
        worker.join().expect("monitor observed close");
        assert!(token.is_cancelled());
        Ok(())
    }

    #[test]
    fn preset_is_one_bounded_typed_document() {
        assert!(hevc_preset(r#"{"id":"hevc-software-quality","version":1}"#).is_ok());
        for invalid in [
            r#"{"id":"hevc-software-quality","version":1,"version":1}"#,
            r#"{"id":"hevc-software-quality","version":1,"args":["-y"]}"#,
            r#"{"id":"hevc-macos-quality","version":1}"#,
            "null",
        ] {
            assert!(hevc_preset(invalid).is_err());
        }
        let long = format!("{}{}", " ".repeat(1024), r#"{"id":"hevc-software-quality","version":1}"#);
        assert!(hevc_preset(&long).is_err());
    }
}

struct CliVideoProgress;

impl ProgressReporter for CliVideoProgress {
    fn on_event(&self, event: &ProgressEvent) {
        eprintln!("{}", event.message);
    }
}

fn emit<T: serde::Serialize>(value: &T, format: &str) -> Result<()> {
    match format.to_ascii_lowercase().as_str() {
        "json" => println!("{}", serde_json::to_string_pretty(value)?),
        "yaml" | "yml" => print!("{}", serde_yaml_ng::to_string(value)?),
        "text" => print!("{}", serde_yaml_ng::to_string(value)?),
        other => {
            anyhow::bail!("unknown video output format '{other}'; supported: text, json, yaml")
        }
    }
    Ok(())
}
