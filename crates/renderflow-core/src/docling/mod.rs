//! Explicit synthetic-PDF evaluation. No graph provider, installer or default route.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

use crate::artifact::{Artifact, ArtifactDescriptor, ArtifactStorageClass, ArtifactStore, CanonicalFormat, MediaType};
use crate::intake::{IntakeEngine, IntakeRequest};
use crate::process::{ProcessCancellationToken, ProcessEnvironment, ProcessExecutor, ProcessExpectedOutput, ProcessNetworkPolicy, ProcessRequest, ProcessResult, ProcessTermination};
use crate::publication::local::{self, FileSubject};

mod projection;
mod comparison;
pub use comparison::{compare_document,FixtureComparison,RegionComparison};
pub use projection::{DocumentObservation, Region};
#[cfg(test)]
mod tests;

pub const REQUEST_SCHEMA: &str = "renderflow.docling-evaluation-request/v1";
pub const REPORT_SCHEMA: &str = "renderflow.docling-evaluation/v2";
pub const DOCLING_VERSION: &str = "2.157.0";
pub const UPSTREAM_REVISION: &str = "260458bef5e3c2ac86f5f960e220d7a27b8baea5";
pub const FIXTURE: &[u8] = include_bytes!("../../data/docling/pilot.pdf");
const MODEL_LIMIT: usize = 256 * 1024 * 1024;
const MODEL_TOTAL_LIMIT: u64 = 512 * 1024 * 1024;
const JSON_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeLock {
    pub path: PathBuf,
    pub sha256: String,
}

/// Paths are private caller inputs. A lock-file digest does not attest to the
/// complete installed Python environment; qualification deliberately stays false.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationRequest {
    pub schema: String,
    pub enabled: bool,
    pub executable: PathBuf,
    pub executable_sha256: String,
    pub runtime_lock: RuntimeLock,
    pub model_root: PathBuf,
    pub model_manifest: Vec<FileSubject>,
    pub timeout_seconds: u64,
    pub max_output_bytes: usize,
}

impl EvaluationRequest {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 64 * 1024, "docling.request.limit");
        let request: Self = local::parse(bytes)?;
        request.validate()?;
        Ok(request)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(self.schema == REQUEST_SCHEMA && self.enabled, "docling.explicit_selection.required");
        ensure!(cfg!(unix), "docling.platform: first evaluation is Unix-only, unqualified");
        ensure!(self.executable.is_absolute() && self.runtime_lock.path.is_absolute()
            && self.model_root.is_absolute(), "docling.paths.absolute");
        for path in [&self.executable, &self.runtime_lock.path, &self.model_root] {
            let text = path.to_str().context("docling.paths.utf8")?;
            ensure!(text.len() <= 4096 && !text.chars().any(char::is_control), "docling.paths.text");
        }
        digest(&self.executable_sha256)?;
        digest(&self.runtime_lock.sha256)?;
        ensure!((1..=300).contains(&self.timeout_seconds)
            && (1..=JSON_LIMIT).contains(&self.max_output_bytes), "docling.resource_bounds");
        ensure!(!self.model_manifest.is_empty() && self.model_manifest.len() <= 128, "docling.models.count");
        let mut paths = BTreeSet::new();
        let mut total = 0_u64;
        for file in &self.model_manifest {
            digest(&file.sha256)?;
            ensure!(file.size_bytes > 0 && file.size_bytes <= MODEL_LIMIT as u64, "docling.model.bytes");
            let parts: Vec<_> = file.path.split('/').collect();
            ensure!(!parts.is_empty() && parts.len() <= 8 && paths.insert(&file.path), "docling.model.path");
            for part in parts {
                local::identifier(part)?;
                ensure!(part != "." && part != "..", "docling.model.path");
            }
            total = total.checked_add(file.size_bytes).context("docling.models.overflow")?;
        }
        ensure!(total <= MODEL_TOTAL_LIMIT, "docling.models.total");
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessObservation {
    pub phase: String,
    pub termination: String,
    pub exit_code: Option<i32>,
    pub duration_ms: Option<u64>,
    pub stdout_bytes: u64,
    pub stderr_bytes: u64,
    pub capture_truncated: bool,
    pub expected_outputs_satisfied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineObservation {
    pub artifact: Artifact,
    pub duration_ms: u64,
    pub format: Option<String>,
    pub media_type: String,
    pub metadata_keys: Vec<String>,
    pub extracted_artifacts: usize,
}

/// A review packet, never publishing authority or an adopted conversion route.
/// Process timing is observed; peak RSS and semantic fidelity remain unavailable.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationReport {
    pub schema: String,
    pub profile: String,
    pub upstream_revision: String,
    pub required_provider_version: String,
    pub observed_provider_version: Option<String>,
    pub executable_sha256: String,
    pub runtime_lock_sha256: String,
    pub model_manifest: Artifact,
    pub source: Artifact,
    pub baseline: BaselineObservation,
    pub document: Option<Artifact>,
    pub observation: Option<DocumentObservation>,
    #[serde(default)]
    pub fixture_comparison:Option<FixtureComparison>,
    pub processes: Vec<ProcessObservation>,
    pub status: String,
    pub adoption_decision: String,
    pub peak_rss_bytes: Option<u64>,
    pub offline_qualified: bool,
    pub runtime_qualified: bool,
    pub release_ready: bool,
    pub limitations: Vec<String>,
    #[serde(default)]
    pub files: Vec<FileSubject>,
}

/// Executes only after explicit selection. Uses the existing process service,
/// native intake, CAS and new-directory publication; original models/lock remain
/// read-only. Selected model bytes are copied to a fresh private work directory.
pub fn evaluate(
    request: &EvaluationRequest,
    output: &Path,
    token: ProcessCancellationToken,
) -> Result<EvaluationReport> {
    request.validate()?;
    ensure!(!token.is_cancelled(), "docling.cancelled");
    ensure!(matches!(fs::symlink_metadata(output), Err(ref e) if e.kind() == std::io::ErrorKind::NotFound),
        "docling.output: must be a new directory");
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    ensure!(parent.is_dir(), "docling.output.parent");
    let parent = fs::canonicalize(parent)?;
    let work = tempfile::Builder::new().prefix(".renderflow-docling-").tempdir_in(parent)?;
    let models = work.path().join("models");
    let cache = work.path().join("cache");
    fs::create_dir(&models)?;
    fs::create_dir(&cache)?;
    let source_path = work.path().join("pilot.pdf");
    fs::write(&source_path, FIXTURE)?;
    observe_pins(request)?;
    let mut capture = local::Capture::with_maximum_total(&request.model_root, token.clone(), MODEL_TOTAL_LIMIT)?;
    for file in &request.model_manifest {
        let bytes = capture.read(&file.path, MODEL_LIMIT)?;
        ensure!(bytes.len() as u64 == file.size_bytes && local::sha256(&bytes) == file.sha256,
            "docling.model.pin_mismatch");
        let path = models.join(&file.path);
        fs::create_dir_all(path.parent().context("docling.model.parent")?)?;
        fs::write(path, bytes)?;
    }
    ensure!(!token.is_cancelled(), "docling.cancelled");
    let store = ArtifactStore::new(work.path().join("artifacts"))?;
    let source = artifact(&store, FIXTURE, "pdf", "application/pdf", None)?;
    let started = Instant::now();
    let baseline = IntakeEngine::new().intake(&IntakeRequest::from_path(&source_path), &store)?;
    let baseline_ms = elapsed_ms(started);
    let baseline_artifact = artifact(&store, &serde_json::to_vec(&baseline)?, "json", "application/json", Some(&source))?;
    let model_manifest = artifact(&store, &serde_json::to_vec(&request.model_manifest)?, "json", "application/json", None)?;
    let mut report = EvaluationReport {
        schema: REPORT_SCHEMA.into(),
        profile: "synthetic-pdf-standard-cpu-no-ocr-v1".into(),
        upstream_revision: UPSTREAM_REVISION.into(),
        required_provider_version: DOCLING_VERSION.into(),
        observed_provider_version: None,
        executable_sha256: request.executable_sha256.clone(),
        runtime_lock_sha256: request.runtime_lock.sha256.clone(),
        model_manifest,
        source,
        baseline: BaselineObservation {
            artifact: baseline_artifact,
            duration_ms: baseline_ms,
            format: baseline.profile.format,
            media_type: baseline.profile.media_type,
            metadata_keys: baseline.profile.metadata.keys().cloned().collect(),
            extracted_artifacts: baseline.discovered.len(),
        },
        document: None,
        observation: None,
        fixture_comparison:None,
        processes: vec![],
        status: "provider_unavailable".into(),
        adoption_decision: "defer".into(),
        peak_rss_bytes: None,
        offline_qualified: false,
        runtime_qualified: false,
        release_ready: false,
        limitations: vec![
            "Synthetic one-page fixture only; native intake is structural detection, not an equivalent semantic converter.".into(),
            "Expected-text and region presence are observations, not semantic accuracy, reading-order, table fidelity or image-quality scores.".into(),
            "OCR and enrichments are disabled; picture pixels are placeholders. Unlocalized items remain counted without invented boxes.".into(),
            "Offline environment flags and network-deny intent are not an OS network sandbox; no offline qualification.".into(),
            "Entrypoint and declared lock/model bytes are pinned; installed interpreter, transitive libraries and model licenses still require qualification.".into(),
            "Wall-clock process durations exclude model staging; peak memory is unavailable. Timeout/output bounds do not impose a whole-tree disk or RSS cap.".into(),
            "Raw process logs are omitted. Raw retained Docling/baseline JSON is private evidence and may include local provider paths.".into(),
            "Retained evidence does not refresh current executable/models or authenticate the provider. Defaults, Flow routes and release status are unchanged.".into(),
        ],
        files: vec![],
    };
    let executor = ProcessExecutor::new();
    let probe = process_request(request, work.path(), &cache, &token)
        .args(["convert", "--version"]).timeout(Duration::from_secs(10));
    match executor.execute(probe) {
        Ok(result) => {
            let version_ok = result.is_success() && version_matches(result.stdout().bytes());
            report.processes.push(observation("version", &result));
            if version_ok {
                report.observed_provider_version = Some(DOCLING_VERSION.into());
                let destination = work.path().join("pilot.json");
                let conversion = conversion_request(request, work.path(), &cache, &models, &destination, &token);
                match executor.execute(conversion) {
                    Ok(result) => {
                        report.processes.push(observation("convert", &result));
                        report.status = if result.is_success() { "output_refused" } else { "conversion_failed" }.into();
                        if result.is_success() {
                            if let Ok(bytes) = local::read_file(&destination, request.max_output_bytes) {
                                // Keep bounded producer output even if semantic projection refuses it.
                                report.document = Some(artifact(&store, &bytes, "json", "application/json", Some(&report.source))?);
                                if let Ok(projected) = projection::project(&bytes) {
                                    report.fixture_comparison=Some(compare_document(&bytes)?);
                                    report.observation = Some(projected);
                                    report.status = "observed_unqualified".into();
                                }
                            }
                        }
                    }
                    Err(_) => {
                        report.status = "conversion_failed".into();
                        report.processes.push(launch_refusal("convert"));
                    }
                }
            } else {
                report.status = "provider_version_refused".into();
            }
        }
        Err(_) => report.processes.push(launch_refusal("version")),
    }
    ensure!(!token.is_cancelled(), "docling.cancelled");
    observe_pins(request)?;
    ensure!(local::read_file(&source_path, FIXTURE.len())? == FIXTURE, "docling.fixture.changed");
    let mut staged = local::Capture::with_maximum_total(&models, token.clone(), MODEL_TOTAL_LIMIT)?;
    for file in &request.model_manifest {
        let bytes = staged.read(&file.path, MODEL_LIMIT)?;
        ensure!(bytes.len() as u64 == file.size_bytes && local::sha256(&bytes) == file.sha256,
            "docling.staged_model.changed");
    }
    let mut members = BTreeMap::new();
    for item in [&report.source, &report.baseline.artifact, &report.model_manifest]
        .into_iter().chain(report.document.iter())
    {
        store.verify(item)?;
        let relative = item.payload().relative_path().to_str().context("docling.artifact.path")?;
        members.insert(format!("artifacts/{relative}"), store.read_bytes(item)?);
    }
    let receipt = local::publish(output, &members, "evaluation.json", serde_json::to_value(report)?, token)?;
    serde_json::from_value(receipt).context("docling.report.contract")
}

fn digest(value: &str) -> Result<()> {
    ensure!(value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "docling.sha256");
    Ok(())
}

fn observe_pins(request: &EvaluationRequest) -> Result<()> {
    let executable = local::read_file(&request.executable, 16 * 1024 * 1024)?;
    ensure!(local::sha256(&executable) == request.executable_sha256, "docling.executable.pin_mismatch");
    let lock = local::read_file(&request.runtime_lock.path, 2 * 1024 * 1024)?;
    ensure!(!lock.is_empty() && local::sha256(&lock) == request.runtime_lock.sha256, "docling.runtime_lock.pin_mismatch");
    Ok(())
}

fn artifact(store: &ArtifactStore, bytes: &[u8], format: &str, media_type: &str, source: Option<&Artifact>) -> Result<Artifact> {
    let mut descriptor = ArtifactDescriptor::new(CanonicalFormat::new(format)?, MediaType::new(media_type)?, if format == "pdf" && source.is_none() { ArtifactStorageClass::Source } else { ArtifactStorageClass::Intermediate });
    if let Some(source) = source {
        descriptor = descriptor.with_source(source.id().clone());
    }
    store.put_bytes(bytes, descriptor)
}

fn process_request(request: &EvaluationRequest, work: &Path, cache: &Path, token: &ProcessCancellationToken) -> ProcessRequest {
    let environment = ProcessEnvironment::clear()
        .set("PATH", "/usr/bin:/bin")
        .set("HOME", cache.to_string_lossy())
        .set("XDG_CACHE_HOME", cache.to_string_lossy())
        .set("HF_HOME", cache.to_string_lossy())
        .set("TORCH_HOME", cache.to_string_lossy())
        .set("HF_HUB_OFFLINE", "1")
        .set("TRANSFORMERS_OFFLINE", "1")
        .set("HF_HUB_DISABLE_TELEMETRY", "1")
        .set("DO_NOT_TRACK", "1")
        .set("PYTHONNOUSERSITE", "1")
        .set("PYTHONDONTWRITEBYTECODE", "1")
        .set("OMP_NUM_THREADS", "1")
        .set("TOKENIZERS_PARALLELISM", "false");
    ProcessRequest::direct(request.executable.to_string_lossy())
        .working_directory(work).environment(environment)
        .capture_limit(64 * 1024).timeout(Duration::from_secs(request.timeout_seconds))
        .cancellation(token.clone()).network_policy(ProcessNetworkPolicy::Deny)
        .redact_value(request.executable.to_string_lossy())
        .redact_value(work.to_string_lossy())
}

fn conversion_request(request: &EvaluationRequest, work: &Path, cache: &Path, models: &Path, output: &Path, token: &ProcessCancellationToken) -> ProcessRequest {
    process_request(request, work, cache, token)
        .args(["convert", "--from", "pdf", "--to", "json", "--pipeline", "standard",
            "--pdf-backend", "docling_parse", "--device", "cpu", "--num-threads", "1",
            "--parser-threads", "1", "--no-ocr", "--tables", "--table-mode", "accurate",
            "--no-enable-remote-services", "--no-allow-external-plugins",
            "--image-export-mode", "placeholder", "--abort-on-error", "--fail-on", "partial",
            "--page-range", "1-1", "--document-timeout"])
        .arg(request.timeout_seconds.to_string())
        .arg("--artifacts-path").sensitive_arg(models.to_string_lossy())
        .arg("--output-file").sensitive_arg(output.to_string_lossy())
        .sensitive_arg(work.join("pilot.pdf").to_string_lossy())
        .expect_output(ProcessExpectedOutput::file(output).require_non_empty().max_bytes(request.max_output_bytes as u64))
}

fn version_matches(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    let versions: Vec<_> = text.lines().filter_map(|line| line.strip_prefix("Docling version: ")).collect();
    versions == [DOCLING_VERSION]
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn observation(phase: &str, result: &ProcessResult) -> ProcessObservation {
    let (termination, exit_code) = match result.termination() {
        ProcessTermination::Exited { code } => ("exited", Some(code)),
        ProcessTermination::Signaled => ("signaled", None),
        ProcessTermination::TimedOut => ("timed_out", None),
        ProcessTermination::Cancelled => ("cancelled", None),
        ProcessTermination::OutputLimitExceeded => ("output_limit_exceeded", None),
    };
    ProcessObservation {
        phase: phase.into(), termination: termination.into(), exit_code,
        duration_ms: Some(result.duration_ms()),
        stdout_bytes: result.stdout().total_bytes(), stderr_bytes: result.stderr().total_bytes(),
        capture_truncated: result.stdout().truncated() || result.stderr().truncated(),
        expected_outputs_satisfied: result.output_failures().is_empty(),
    }
}

fn launch_refusal(phase: &str) -> ProcessObservation {
    ProcessObservation { phase: phase.into(), termination: "launch_refused".into(),
        exit_code: None, duration_ms: None, stdout_bytes: 0, stderr_bytes: 0, capture_truncated: false, expected_outputs_satisfied: false }
}
