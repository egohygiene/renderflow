//! Frozen source, pure plan, and fresh no-replace publication for native SVG operations.
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use crate::artifact::{ArtifactDescriptor, ArtifactStorageClass, ArtifactStore};
use crate::evidence::{run_id, sha256_serialized, unix_time_ms, ArtifactEvidence, ArtifactManifest,
    ArtifactRole, CacheDisposition, DiagnosticSeverity, ExecutionDiagnostic, FidelityDeclaration,
    ProducerEvidence, RunManifest, RunState, StepEvidence, StepState, ValidationState,
    ValidatorEvidence, ARTIFACT_MANIFEST_SCHEMA_V1, RUN_MANIFEST_SCHEMA_V1};
use crate::evidence::files::{self, BundleRoot, ExpectedFile};
use crate::evidence::verification::VerificationLimits;
use crate::graph::{ArtifactForest, ForestBranch, ForestBranchState, ForestExecutionEvidence,
    ForestTargetExecution, ForestTargetOutcome, FOREST_EXECUTION_SCHEMA_V1};
use crate::process::ProcessCancellationToken;
use super::{admission, raster, viewport, SvgOperation, SVG_PLAN_V1, SVG_TOOL_ID, SVG_TRANSFORM_ID};

#[derive(Debug, Clone)]
pub struct SvgRequest {
    pub input: PathBuf,
    pub operation: SvgOperation,
    pub output_name: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SvgLimits {
    pub max_output_bytes: u64,
    pub max_storage_bytes: u64,
}
impl Default for SvgLimits {
    fn default() -> Self { Self { max_output_bytes:64*1024*1024, max_storage_bytes:256*1024*1024 } }
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SvgPlan {
    pub schema: String,
    pub source_sha256: String,
    pub source_bytes: u64,
    pub geometry: admission::RootGeometry,
    pub operation: SvgOperation,
    pub output_name: String,
    pub output_format: String,
    pub provider_profile: String,
    pub raster_geometry: Option<raster::RasterGeometry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewport_effect: Option<viewport::ViewportEffect>,
    pub limits: SvgLimits,
    pub intent_sha256: String,
    pub runtime_qualified: bool,
    pub review_required: bool,
}
struct SourceSnapshot {
    requested: PathBuf,
    root: BundleRoot,
    relative: String,
    metadata: Metadata,
    bytes: Vec<u8>,
}
pub struct ResolvedSvg {
    plan: SvgPlan,
    snapshot: SourceSnapshot,
}
impl ResolvedSvg {
    pub fn plan(&self) -> &SvgPlan { &self.plan }
    pub fn source_path(&self) -> &Path { &self.snapshot.requested }
    pub fn verify_source(&self, cancellation:&ProcessCancellationToken) -> Result<()> {
        let path=self.snapshot.root.path.join(&self.snapshot.relative);
        ensure!(fs::canonicalize(&self.snapshot.requested)? == path
            && files::same_identity(&self.snapshot.metadata,&fs::symlink_metadata(&path)?,true),
            "svg.source.changed: selected source identity changed after planning");
        let limits=VerificationLimits {max_file_bytes:admission::MAX_INPUT_BYTES as u64,..VerificationLimits::default()};
        files::observe(&self.snapshot.root,&self.snapshot.relative,
            ExpectedFile{size_bytes:self.plan.source_bytes,sha256:&self.plan.source_sha256},
            &limits,Instant::now(),cancellation,&mut std::io::sink())?;
        Ok(())
    }
}
fn digest(bytes:&[u8])->String { format!("{:x}",Sha256::digest(bytes)) }
fn filename(value:&str,format:&str)->Result<()> {
    ensure!(value.len() <= 128 && !value.starts_with('.') && value.ends_with(&format!(".{format}"))
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte)),
        "svg.output.name: choose a bounded plain filename with the operation's extension");
    let folded=value.to_ascii_lowercase();
    ensure!(!["source.svg","svg-plan.json","svg-run.json","build-plan.json","renderflow-run.json"].contains(&folded.as_str()), "svg.output.name: reserved evidence filename");
    let stem=value.split('.').next().unwrap_or_default().to_ascii_uppercase();
    ensure!(!matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9"),
        "svg.output.name: reserved portable filename");
    Ok(())
}
pub fn resolve(request:SvgRequest,limits:SvgLimits)->Result<ResolvedSvg> {
    ensure!(limits.max_output_bytes > 0 && limits.max_output_bytes <= 64*1024*1024
        && limits.max_storage_bytes > 0 && limits.max_storage_bytes <= 256*1024*1024,
        "svg.budget: output/storage bounds exceed native profile");
    let before=fs::symlink_metadata(&request.input).context("svg.source: source is unavailable")?;
    ensure!(before.is_file() && !before.file_type().is_symlink() && before.len() <= admission::MAX_INPUT_BYTES as u64,
        "svg.source: use a regular non-linked SVG within4MiB");
    let parent=fs::canonicalize(request.input.parent().filter(|path|!path.as_os_str().is_empty()).unwrap_or_else(||Path::new(".")))?;
    let root=BundleRoot::new(&parent)?;
    let relative=request.input.file_name().and_then(|name|name.to_str()).context("svg.source.path: UTF-8 filename required")?.to_owned();
    let path=root.path.join(&relative);
    let mut bytes=Vec::new();
    let file=File::open(&path)?;
    ensure!(files::same_identity(&before,&file.metadata()?,true),"svg.source.changed: source changed before bounded capture");
    file.take(admission::MAX_INPUT_BYTES as u64+1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= admission::MAX_INPUT_BYTES, "svg.source.bytes: input grew beyond its bound");
    let document=admission::parse_document(&bytes)?;
    let geometry=admission::inspect_document(&document)?;
    let (format,raster_geometry,viewport_effect)=match &request.operation {
        SvgOperation::Raster{settings} => ("png",Some(raster::plan(&bytes,settings)?),None),
        SvgOperation::Viewport{settings} => {
            let prepared=viewport::prepare(&bytes,settings)?;
            ensure!(prepared.bytes.len() as u64 <= limits.max_output_bytes,
                "svg.viewport.output_budget: predicted derivative exceeds selected output bound");
            ("svg",None,Some(prepared.effect))
        }
    };
    filename(&request.output_name,format)?;
    let source_sha256=digest(&bytes);
    let intent_sha256=sha256_serialized(&json!({
        "schema":SVG_PLAN_V1,"source":source_sha256,"bytes":bytes.len(),"geometry":geometry,
        "operation":request.operation,"output_name":request.output_name,"provider":request.operation.provider_profile(),"limits":limits
    }))?.value;
    let provider_profile=request.operation.provider_profile();
    let plan=SvgPlan{schema:SVG_PLAN_V1.to_owned(),source_sha256,source_bytes:bytes.len() as u64,geometry,
        operation:request.operation,output_name:request.output_name,output_format:format.to_owned(),
        provider_profile:provider_profile.to_owned(),raster_geometry,viewport_effect,limits,intent_sha256,
        runtime_qualified:false,review_required:true};
    let snapshot=SourceSnapshot{requested:request.input,root,relative,metadata:before,bytes};
    let resolved=ResolvedSvg{plan,snapshot};
    resolved.verify_source(&ProcessCancellationToken::new())?;
    Ok(resolved)
}
pub fn forest(plan:&SvgPlan)->ArtifactForest {
    ArtifactForest{identity:format!("sha256:{}",plan.intent_sha256),
        policy:json!({"schema":SVG_PLAN_V1,"native_operation":plan,"source_identity_export":false,
            "cache":"fresh_bundle_only; input/settings/renderer/metadata/budgets bound to intent",
            "qualification":"authored_unqualified","publication":"explicit new local bundle"}),
        profiles:vec!["svg_native_v1".to_owned()],intermediates:"none".to_owned(),
        branches:vec![ForestBranch{target_id:format!("svg:{}",plan.intent_sha256),format:plan.output_format.clone(),
            preset:None,template:None,variant:Some("native_operation".to_owned()),role:Some("svg-derivative".to_owned()),
            requirement:"required".to_owned(),options:BTreeMap::new(),state:ForestBranchState::Selected,
            reason_code:"svg.native.operation".to_owned(),reason:"Explicit native derivative; not a source-identity or graph self-edge".to_owned(),
            route:None}],..ArtifactForest::default()}
}
pub fn fidelity(operation:&SvgOperation)->FidelityDeclaration {
    match operation {
        SvgOperation::Raster{..}|SvgOperation::Viewport{..}=>FidelityDeclaration::Lossy,
    }
}
fn check(cancellation:&ProcessCancellationToken)->Result<()> {
    ensure!(!cancellation.is_cancelled(),"svg.execution.cancelled: no completion receipt published");Ok(())
}
pub fn execute(resolved:&ResolvedSvg,output:&Path,cancellation:&ProcessCancellationToken)->Result<RunManifest> {
    check(cancellation)?;
    resolved.verify_source(cancellation)?;
    let output=ArtifactStore::absolute_output_path(output)?;
    ArtifactStore::ensure_new_destination(&output)?;
    let started=unix_time_ms();
    let bytes=match &resolved.plan.operation {
        SvgOperation::Raster{settings}=>raster::render(&resolved.snapshot.bytes,settings,
            resolved.plan.raster_geometry.as_ref().context("svg.plan.geometry: missing raster geometry")?,cancellation)?,
        SvgOperation::Viewport{settings}=>{
            let prepared=viewport::prepare(&resolved.snapshot.bytes,settings)?;
            ensure!(Some(&prepared.effect)==resolved.plan.viewport_effect.as_ref(),
                "svg.viewport.plan_changed: root effects differ from the frozen plan");
            prepared.bytes
        }
    };
    check(cancellation)?;
    ensure!(bytes.len() as u64 <= resolved.plan.limits.max_output_bytes,
        "svg.output.budget: derivative exceeds selected output bound");
    let storage=resolved.plan.source_bytes.checked_mul(4).and_then(|value|value.checked_add((bytes.len() as u64).saturating_mul(3)))
        .and_then(|value|value.checked_add(2*1024*1024)).context("svg.storage.budget: byte arithmetic overflow")?;
    ensure!(storage <= resolved.plan.limits.max_storage_bytes,
        "svg.storage.budget: source/staged/CAS/published-byte envelope exceeds selected bound");
    resolved.verify_source(cancellation)?;
    let scratch=tempfile::tempdir()?;
    let store=ArtifactStore::new(scratch.path())?;
    let source=store.put_bytes(&resolved.snapshot.bytes,
        ArtifactDescriptor::for_format(crate::graph::Format::Svg,ArtifactStorageClass::Source))?;
    let output_format:crate::graph::Format=resolved.plan.output_format.parse()?;
    let terminal=store.put_bytes(&bytes,ArtifactDescriptor::for_format(output_format,ArtifactStorageClass::Terminal)
        .with_source(source.id().clone()).with_metadata("renderflow.svg.plan",serde_json::to_value(&resolved.plan)?)
        .with_metadata("renderflow.target.identity",format!("svg:{}",resolved.plan.intent_sha256)))?;
    check(cancellation)?;
    // Reserve one new directory atomically. Failure may retain this owned partial
    // bundle; it is never reused or automatically deleted after concurrent edits.
    fs::create_dir(&output).context("svg.output.exists: output bundle must be new")?;
    let held_output=BundleRoot::new(&output)?;
    store.materialize_new(&source,&output.join("source.svg"))?;
    held_output.recheck()?;
    store.materialize_new(&terminal,&output.join(&resolved.plan.output_name))?;
    held_output.recheck()?;
    check(cancellation)?;
    resolved.verify_source(cancellation)?;
    let mut source_evidence=ArtifactEvidence::from_artifact(&source,"source",ArtifactRole::Source,"source.svg",
        ProducerEvidence::source(),ValidationState::Valid,FidelityDeclaration::Lossless);
    source_evidence.validation_evidence.push(ValidatorEvidence{validator_id:"svg.inert_source".to_owned(),
        validator_version:"1".to_owned(),provider:resolved.plan.operation.provider_profile().to_owned(),state:ValidationState::Valid,diagnostics:Vec::new()});
    let producer=ProducerEvidence{system:"renderflow".to_owned(),transform:Some(SVG_TRANSFORM_ID.to_owned()),
        capability:Some(resolved.plan.operation.capability().to_owned()),provider:Some(SVG_TOOL_ID.to_owned()),version:Some("1".to_owned())};
    let mut output_evidence=ArtifactEvidence::from_artifact(&terminal,"svg-derivative",ArtifactRole::Terminal,
        &resolved.plan.output_name,producer,ValidationState::Valid,fidelity(&resolved.plan.operation));
    output_evidence.validation_evidence.push(ValidatorEvidence{validator_id:resolved.plan.operation.validator().to_owned(),
        validator_version:"1".to_owned(),provider:resolved.plan.operation.provider_profile().to_owned(),state:ValidationState::Valid,diagnostics:Vec::new()});
    let mut observed_forest=forest(&resolved.plan);
    observed_forest.produced_artifacts=vec![terminal.id().to_string()];
    observed_forest.execution=Some(ForestExecutionEvidence{schema:FOREST_EXECUTION_SCHEMA_V1.to_owned(),
        targets:vec![ForestTargetExecution{target_id:format!("svg:{}",resolved.plan.intent_sha256),
            outcome:ForestTargetOutcome::Published,source_identity:false,artifact_evidence_index:Some(1),
            artifact_id:Some(terminal.id().to_string()),locator:Some(resolved.plan.output_name.clone()),
            producing_step_id:Some("svg.native.operation".to_owned())}]});
    let execution_digest=sha256_serialized(&resolved.plan)?;
    let id=run_id(&execution_digest,started);
    let completed=unix_time_ms().max(started);
    let manifest=RunManifest{schema_version:RUN_MANIFEST_SCHEMA_V1.to_owned(),run_id:id.clone(),
        execution_plan_digest:execution_digest.clone(),source_spec_digest:execution_digest,
        engine_version:env!("CARGO_PKG_VERSION").to_owned(),started_at_unix_ms:started,completed_at_unix_ms:completed,
        state:RunState::Complete,artifact_manifest:ArtifactManifest{schema_version:ARTIFACT_MANIFEST_SCHEMA_V1.to_owned(),
            run_id:id,output_dir:".".to_owned(),outputs:vec![resolved.plan.output_name.clone()],
            artifacts:vec![source_evidence,output_evidence]},steps:vec![StepEvidence{
                step_id:"svg.native.operation".to_owned(),transform:SVG_TRANSFORM_ID.to_owned(),transform_version:"1".to_owned(),
                capability:Some(resolved.plan.operation.capability().to_owned()),provider:Some(SVG_TOOL_ID.to_owned()),
                input_artifacts:vec![source.id().to_string()],output_artifacts:vec![terminal.id().to_string()],
                configuration_digest:sha256_serialized(&resolved.plan.operation)?,started_at_unix_ms:started,
                completed_at_unix_ms:completed,duration_ms:completed-started,state:StepState::Complete,
                cache:CacheDisposition::Miss,validation:ValidationState::Valid,fidelity:fidelity(&resolved.plan.operation),
                skip_reason:None,diagnostics:Vec::new()}],
        diagnostics:vec![ExecutionDiagnostic{severity:DiagnosticSeverity::Info,code:"svg.evidence.scope".to_owned(),step_id:None,
            message:"Native SVG derivative with bounded inert-source/canonical-output checks; no visual-quality, runtime/platform qualification, source approval or publication authority is inferred. No shared cache/checkpoint reuse.".to_owned()}],
        toolchain:None,artifact_forest:Some(observed_forest)};
    write_new(&held_output,"svg-plan.json",&serde_json::to_vec(&resolved.plan)?)?;
    check(cancellation)?;
    resolved.verify_source(cancellation)?;
    verify_published(&held_output,&manifest,cancellation)?;
    write_new(&held_output,"svg-run.json",&serde_json::to_vec_pretty(&manifest)?)?;
    Ok(manifest)
}
pub(crate) fn write_new(root:&BundleRoot,name:&str,bytes:&[u8])->Result<PathBuf> {
    ensure!(bytes.len() <= 2*1024*1024,"svg.receipt.budget: evidence exceeds2MiB");
    root.recheck()?;
    let path=root.path.join(name);
    let mut staged=tempfile::NamedTempFile::new_in(&root.path)?;
    staged.write_all(bytes)?;staged.as_file().sync_all()?;
    ArtifactStore::persist_new(staged,&path)?;
    root.recheck()?;
    Ok(path)
}

pub(crate) fn verify_published(root:&BundleRoot,manifest:&RunManifest,cancellation:&ProcessCancellationToken)->Result<()> {
    let limits=VerificationLimits{max_file_bytes:64*1024*1024,..VerificationLimits::default()};
    for artifact in &manifest.artifact_manifest.artifacts {
        files::observe(root,&artifact.locator,ExpectedFile{size_bytes:artifact.size_bytes,sha256:&artifact.digest.value},
            &limits,Instant::now(),cancellation,&mut std::io::sink())?;
    }
    Ok(())
}
