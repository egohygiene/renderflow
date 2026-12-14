//! Exact retained relationships only. No store creation, inference or approval.
use super::*;
use crate::evidence::files::BundleRoot;
use serde::{Deserialize, Serialize};
use std::fs;

pub const STATUS_SCHEMA: &str = "renderflow.summary-status/v1";
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BundleReceipt {
    schema_version: String,
    status: SummaryStatus,
    candidate_id: Option<String>,
    publication_approved: bool,
    runtime_qualified: bool,
    files: Vec<local::FileSubject>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    pub schema_version: String,
    pub receipt_sha256: String,
    pub status: SummaryStatus,
    pub candidate_id: Option<String>,
    pub plan: SummaryPlan,
    pub files: Vec<local::FileSubject>,
    /// Store-relative dependencies, separate from bundle-relative files.
    pub dependencies: Vec<local::FileSubject>,
    pub review_required: bool,
    pub semantics_verified: bool,
    pub runtime_qualified: bool,
    pub publication_approved: bool,
    pub scope: String,
}
pub const SCOPE: &str = "retained byte and candidate relationships only; no fresh inference, semantic review, runtime attestation or publication authority";

fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn equal<A: Serialize, B: Serialize>(a: &A, b: &B) -> Result<bool> {
    Ok(serde_json::to_value(a)? == serde_json::to_value(b)?)
}
/// Bind the persisted candidate to the outcome's exact native evidence. This
/// establishes consistency, not authenticated execution or semantic correctness.
pub fn validate_outcome(outcome: &SummaryOutcome) -> Result<()> {
    ensure!(outcome.schema_version == "renderflow.summary-outcome/v1"
        && outcome.plan.schema_version == "renderflow.summary-plan/v1"
        && digest(&outcome.plan.recipe_sha256)
        && digest(&outcome.plan.profile.profile_sha256)
        && !outcome.plan.profile.runtime_qualified
        && outcome.plan.coverage_note == COVERAGE
        && (1..=8).contains(&outcome.plan.sources.len())
        && (1..=64).contains(&outcome.plan.slice_ids.len())
        && outcome.plan.selected_input_bytes <= 131072
        && outcome.operation.attempt_ceiling == 1
        && outcome.operation.observed_attempts.is_none_or(|n| n <= 1)
        && outcome.operation.cost_microunits.is_none()
        && outcome.operation.cost_status == "unknown",
        "summary.retained.outcome_contract");
    if outcome.status != SummaryStatus::AwaitingReview {
        ensure!(outcome.candidate.is_none() && outcome.artifact.is_none(),
            "summary.retained.no_candidate_state");
        if outcome.status == SummaryStatus::Disabled {
            ensure!(outcome.execution.is_none()
                && outcome.operation.observed_attempts == Some(0),
                "summary.retained.disabled_execution");
        }
        return Ok(());
    }
    let candidate = outcome.candidate.as_ref().context("summary.retained.candidate_missing")?;
    let artifact = outcome.artifact.as_ref().context("summary.retained.artifact_missing")?;
    let execution = outcome.execution.as_ref().context("summary.retained.execution_missing")?;
    validate_candidate(candidate)?;
    let skill = skill()?;
    let ids: Vec<_> = candidate.slices.iter().map(|slice| slice.evidence_id.clone()).collect();
    let expected_input = json!({"evidence":candidate.slices,"coverage":COVERAGE});
    ensure!(candidate.recipe_sha256 == outcome.plan.recipe_sha256
        && equal(&candidate.sources, &outcome.plan.sources)?
        && ids == outcome.plan.slice_ids
        && serde_json::to_vec(&expected_input)?.len() == outcome.plan.selected_input_bytes
        && candidate.processing.profile_sha256 == outcome.plan.profile.profile_sha256
        && candidate.processing.skill_id == SKILL_ID
        && candidate.processing.skill_version == SKILL_VERSION
        && execution.skill_id == SKILL_ID
        && execution.skill_version == SKILL_VERSION
        && candidate.processing.skill_sha256 == execution.skill_digest.value
        && candidate.processing.input_sha256 == execution.input_digest.value
        && candidate.processing.input_sha256 == local::sha256(&serde_json::to_vec(&expected_input)?)
        && candidate.processing.output_schema_sha256 == execution.output_schema_digest.value
        && candidate.processing.output_schema_sha256 == local::sha256(&serde_json::to_vec(&skill.output_schema)?)
        && candidate.processing.settings_sha256 == execution.settings_digest.value
        && candidate.processing.hygiene_sha256 == execution.hygiene_policy_digest.value
        && candidate.processing.cache_identity == execution.cache_identity.value
        && equal(&candidate.processing.model, &execution.identity)?
        && execution.output_state == AiCandidateState::Candidate
        && execution.approval_required
        && outcome.operation.observed_attempts == Some(1)
        && artifact.digest().value() == local::sha256(&serde_json::to_vec_pretty(candidate)?)
        && artifact.size_bytes() == serde_json::to_vec_pretty(candidate)?.len() as u64,
        "summary.retained.native_join");
    Ok(())
}

/// Caller supplies the externally retained receipt digest. Reads only existing
/// regular confined files; missing CAS/output is never initialized or repaired.
pub fn status(
    output_root: &Path,
    receipt_sha256: &str,
    store_root: &Path,
    token: ProcessCancellationToken,
) -> Result<Status> {
    ensure!(digest(receipt_sha256), "summary.retained.receipt_digest");
    let root = BundleRoot::new(output_root)?;
    let mut capture = local::Capture::new(output_root, token.clone())?;
    let bytes = capture.read("summary-receipt.json", 65536)?;
    ensure!(local::sha256(&bytes) == receipt_sha256, "summary.retained.receipt_changed");
    let receipt: BundleReceipt = crate::evidence::json::object(&bytes, 65536)?;
    ensure!(receipt.schema_version == "renderflow.summary-bundle/v1"
        && !receipt.publication_approved && !receipt.runtime_qualified,
        "summary.retained.receipt_contract");
    let expected: BTreeSet<&str> = if receipt.status == SummaryStatus::AwaitingReview {
        ["outcome.json", "candidate.json"].into_iter().collect()
    } else {
        ["outcome.json"].into_iter().collect()
    };
    ensure!(receipt.files.len() == expected.len()
        && receipt.files.iter().map(|f| f.path.as_str()).collect::<BTreeSet<_>>() == expected,
        "summary.retained.file_membership");
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(output_root)? {
        let entry = entry?;
        ensure!(names.len() < 3 && entry.file_type()?.is_file()
            && !entry.file_type()?.is_symlink(), "summary.retained.extra_or_nonfile");
        names.insert(entry.file_name());
    }
    let mut expected_names: BTreeSet<_> = expected.iter().map(|name| std::ffi::OsString::from(*name)).collect();
    expected_names.insert("summary-receipt.json".into());
    ensure!(names == expected_names, "summary.retained.extra_or_missing_member");
    let mut payloads = BTreeMap::new();
    for file in &receipt.files {
        let bytes = capture.read(&file.path, local::MAX_JSON)?;
        ensure!(digest(&file.sha256) && file.size_bytes == bytes.len() as u64
            && file.sha256 == local::sha256(&bytes), "summary.retained.payload_changed");
        payloads.insert(file.path.as_str(), bytes);
    }
    let outcome: SummaryOutcome = crate::evidence::json::object(
        payloads.get("outcome.json").context("summary.retained.outcome_missing")?, local::MAX_JSON)?;
    validate_outcome(&outcome)?;
    ensure!(outcome.status == receipt.status
        && receipt.candidate_id.as_deref() == outcome.candidate.as_ref().map(|c| c.candidate_id.as_str()),
        "summary.retained.state_mismatch");
    let mut dependencies = Vec::new();
    if let (Some(candidate), Some(artifact)) = (&outcome.candidate, &outcome.artifact) {
        let candidate_bytes = payloads.get("candidate.json").context("summary.retained.candidate_missing")?;
        let parsed = review::parse_candidate(candidate_bytes)?;
        ensure!(equal(&parsed, candidate)?, "summary.retained.candidate_mismatch");
        let cas = review::observed_artifact_at(store_root, artifact, 131072, token)?;
        ensure!(cas == *candidate_bytes, "summary.retained.cas_mismatch");
        dependencies.push(local::FileSubject {
            path: artifact.payload().relative_path().to_str().context("summary.retained.cas_path")?.into(),
            sha256: artifact.digest().value().into(),
            size_bytes: artifact.size_bytes(),
        });
    }
    capture.check()?;
    root.recheck()?;
    ensure!(capture.read("summary-receipt.json", 65536)? == bytes, "summary.retained.receipt_changed");
    Ok(Status {
        schema_version: STATUS_SCHEMA.into(), receipt_sha256: receipt_sha256.into(),
        status: receipt.status, candidate_id: receipt.candidate_id, plan: outcome.plan,
        files: receipt.files, dependencies, review_required: true,
        semantics_verified: false, runtime_qualified: false, publication_approved: false,
        scope: SCOPE.into(),
    })
}
