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

fn hevc_cancellation() -> Result<crate::process::ProcessCancellationToken> {
    let token = crate::process::ProcessCancellationToken::new();
    let signal = token.clone();
    ctrlc::set_handler(move || signal.cancel())?;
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
    use super::hevc_preset;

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
