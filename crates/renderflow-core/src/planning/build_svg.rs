//! One explicit native SVG operation through the canonical build lifecycle.
//! This adapter does not add SVG graph self-edges or a second renderer.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component,Path,PathBuf};
use std::sync::{atomic::AtomicBool,Arc};
use anyhow::{ensure,Context,Result};
use super::{CanonicalExecutionResult,PlanningRequest};
use crate::image::svg::{self,SvgRequest};
use crate::evidence::{run_id,sha256_serialized,unix_time_ms,ArtifactManifest,DiagnosticSeverity,
    ExecutionDiagnostic,RunManifest,RunState,ARTIFACT_MANIFEST_SCHEMA_V1,RUN_MANIFEST_SCHEMA_V1};
use crate::evidence::files::BundleRoot;
use crate::graph::execution_plan::{EdgeType,ExecutionMetadata,ExecutionWave,NodeType,PlanEdge,PlanNode,
    ForestExecutionEvidence,ForestTargetExecution,ForestTargetOutcome,FOREST_EXECUTION_SCHEMA_V1};
use crate::graph::{DiagnosticLevel,ExecutionPlan};
use crate::process::ProcessCancellationToken;
use crate::spec::{LoadedSpec,SourceSpecVersion,SpecV2,TargetSpec};

pub(super) struct ResolvedSvgBuild {
    native:svg::ResolvedSvg, plan:ExecutionPlan, spec:SpecV2, source_version:SourceSpecVersion,
    source_path:PathBuf, output_root:PathBuf, cancellation:ProcessCancellationToken,
}
impl ResolvedSvgBuild {
    pub(super) fn plan(&self)->&ExecutionPlan { &self.plan }
    pub(super) fn spec(&self)->&SpecV2 { &self.spec }
    pub(super) fn source_version(&self)->SourceSpecVersion { self.source_version }
    pub(super) fn source_path(&self)->&Path { &self.source_path }
    pub(super) fn predicted_output_paths(&self)->Result<Vec<PathBuf>> {
        Ok(vec![self.output_root.join(&self.native.plan().output_name)])
    }
    pub(super) fn with_cancellation_flag(mut self,cancellation:Arc<AtomicBool>)->Self {
        self.cancellation=ProcessCancellationToken::from_shared(cancellation);self
    }
}
pub(super) fn resolve(loaded:LoadedSpec,request:&PlanningRequest)->Result<ResolvedSvgBuild> {
    ensure!(!request.all_reachable && request.profile.is_none() && request.exclude.is_empty()
        && request.optimization.is_none(),
        "svg.build.overrides: use exact native targets; --all/profile/exclude/optimization are unsupported");
    ensure!(loaded.source_version==SourceSpecVersion::V2,"svg.build.version: native SVG requires renderflow/v2");
    let mut spec=loaded.spec;
    if let Some(target)=&request.target {
        spec.targets.exact=vec![TargetSpec{format:Some(target.clone()),..TargetSpec::default()}];
    }
    let (policy,limits)=crate::spec::svg::admit(&spec)?;
    let config=fs::canonicalize(&request.config_path).context("svg.build.config: configuration location unavailable")?;
    let parent=config.parent().context("svg.build.config: no parent")?;
    let source_path=relative(parent,spec.sources[0].path.as_deref().context("svg.build.source: missing path")?)?;
    let output_root=relative(parent,&spec.output.bundle_root)?;
    let native=svg::resolve(SvgRequest{input:source_path.clone(),
        output_name:format!("output.{}",policy.operation.output_format()),operation:policy.operation},limits)?;
    if let Some(pin)=&spec.sources[0].sha256 {
        ensure!(pin.eq_ignore_ascii_case(&native.plan().source_sha256),"svg.build.source.sha256: source digest differs from selected pin");
    }
    spec.sources[0].path=Some(path_string(&source_path)?);
    spec.output.bundle_root=path_string(&output_root)?;
    let mut forest=svg::build::forest(native.plan());
    let native_identity=forest.identity.clone();
    forest.policy.as_object_mut().context("svg.build.forest: invalid policy")?.insert("build".to_owned(),
        serde_json::json!({"schema":"renderflow.svg-build-binding/v1","source_spec_digest":sha256_serialized(&spec)?,
            "native_intent":native.plan().intent_sha256,"native_plan_file":"svg-plan.json","native_run_file":"svg-run.json",
            "build_plan_file":"build-plan.json","native_forest_identity":native_identity,
            "source_spec_meaning":"effective normalized renderflow/v2 specification with config-relative paths",
            "qualification":"authored_unqualified"}));
    forest.identity=format!("sha256:{}",sha256_serialized(&forest.policy)?.value);
    let output=native.plan().output_format.clone();
    // A same-format operation remains explicit in the native artifact forest.
    // The format projection contains no invented self-edge or generic DAG wave.
    let same_format=output=="svg";
    let (nodes,edges,waves,metadata)=if same_format {
        (vec![PlanNode{format:"svg".to_owned(),node_type:NodeType::Source}],Vec::new(),Vec::new(),
            ExecutionMetadata{total_nodes:1,total_edges:0,execution_depth:0,execution_waves:0,
                estimated_cost:0.0,estimated_quality:1.0,reused_intermediates:0,output_count:1})
    } else {
        let edge=PlanEdge{from:"svg".to_owned(),to:output.clone(),cost:1.0,quality:0.5,
            input_kind:"single".to_owned(),edge_type:EdgeType::Lossy,
            provider_id:Some(svg::SVG_TOOL_ID.to_owned()),capability_id:Some(native.plan().operation.capability().to_owned()),
            required_provider_ids:Vec::new(),variant_id:Some("native_svg_v1".to_owned()),
            evidence:BTreeMap::from([("provider_profile".to_owned(),native.plan().provider_profile.clone()),
                ("native_intent_sha256".to_owned(),native.plan().intent_sha256.clone()),
                ("quality_meaning".to_owned(),"conservative declaration; no perceptual qualification".to_owned())])};
        (vec![PlanNode{format:"svg".to_owned(),node_type:NodeType::Source},
            PlanNode{format:output.clone(),node_type:NodeType::Output}],
            vec![edge.clone()],vec![ExecutionWave{index:1,edges:vec![edge]}],
            ExecutionMetadata{total_nodes:2,total_edges:1,execution_depth:1,execution_waves:1,
                estimated_cost:1.0,estimated_quality:0.5,reused_intermediates:0,output_count:1})
    };
    let plan=ExecutionPlan{source:"svg".to_owned(),targets:vec![output],optimization:"native_exact".to_owned(),
        nodes,edges,waves,metadata,
        diagnostics:vec![crate::graph::execution_plan::PlanDiagnostic{level:DiagnosticLevel::Info,
            message:if same_format {
                "Explicit viewport transformation selected; inspect its native settings, effects and source lineage in the artifact forest. Runtime and visual quality remain unqualified.".to_owned()
            } else {
                "Explicit bounded native SVG operation; runtime and visual quality remain unqualified".to_owned()
            }}],
        source_artifact:None,source_collection:None,toolchain:None,artifact_forest:Some(forest)};
    Ok(ResolvedSvgBuild{native,plan,spec,source_version:loaded.source_version,source_path,output_root,
        cancellation:ProcessCancellationToken::new()})
}
pub(super) fn execute(resolved:ResolvedSvgBuild,dry_run:bool)->Result<CanonicalExecutionResult> {
    if resolved.cancellation.is_cancelled() { return cancelled(resolved); }
    if dry_run {
        let manifest=unexecuted(&resolved,RunState::Planned)?;
        let outputs=resolved.predicted_output_paths()?.iter().map(|path|path.display().to_string()).collect();
        return Ok(result(&resolved,manifest,None,outputs));
    }
    let mut manifest=svg::execute(&resolved.native,&resolved.output_root,&resolved.cancellation)?;
    resolved.native.verify_source(&resolved.cancellation)?;
    ensure!(!resolved.cancellation.is_cancelled(),"svg.execution.cancelled: no build completion receipt published");
    manifest.execution_plan_digest=sha256_serialized(&resolved.plan)?;
    manifest.source_spec_digest=sha256_serialized(&resolved.spec)?;
    manifest.artifact_manifest.output_dir=resolved.spec.output.bundle_root.clone();
    let planned=resolved.plan.artifact_forest.as_ref().context("svg.build.forest: missing planned forest")?;
    let observed=manifest.artifact_forest.as_mut().context("svg.build.forest: missing observed forest")?;
    ensure!(planned.branches==observed.branches,"svg.build.forest: execution changed selected branches");
    observed.identity=planned.identity.clone();observed.policy=planned.policy.clone();
    let root=BundleRoot::new(&resolved.output_root)?;
    svg::build::write_new(&root,"build-plan.json",&serde_json::to_vec(&resolved.plan)?)?;
    resolved.native.verify_source(&resolved.cancellation)?;
    ensure!(!resolved.cancellation.is_cancelled(),"svg.execution.cancelled: no build completion receipt published");
    svg::build::verify_published(&root,&manifest,&resolved.cancellation)?;
    let path=svg::build::write_new(&root,"renderflow-run.json",&serde_json::to_vec_pretty(&manifest)?)?;
    let outputs=manifest.artifact_manifest.outputs.iter().map(|path|resolved.output_root.join(path).display().to_string()).collect();
    Ok(result(&resolved,manifest,Some(path.display().to_string()),outputs))
}
pub(super) fn cancelled(resolved:ResolvedSvgBuild)->Result<CanonicalExecutionResult> {
    let manifest=unexecuted(&resolved,RunState::Cancelled)?;
    Ok(result(&resolved,manifest,None,Vec::new()))
}
fn unexecuted(resolved:&ResolvedSvgBuild,state:RunState)->Result<RunManifest> {
    let started=unix_time_ms();let execution_plan_digest=sha256_serialized(&resolved.plan)?;
    let id=run_id(&execution_plan_digest,started);
    let mut forest=resolved.plan.artifact_forest.clone().context("svg.build.forest: missing planned forest")?;
    forest.produced_artifacts.clear();
    forest.execution=Some(ForestExecutionEvidence{schema:FOREST_EXECUTION_SCHEMA_V1.to_owned(),
        targets:forest.branches.iter().map(|branch|ForestTargetExecution{target_id:branch.target_id.clone(),
            outcome:if state==RunState::Planned {ForestTargetOutcome::Planned}else{ForestTargetOutcome::NotPublished},
            source_identity:false,artifact_evidence_index:None,artifact_id:None,locator:None,producing_step_id:None}).collect()});
    Ok(RunManifest{schema_version:RUN_MANIFEST_SCHEMA_V1.to_owned(),run_id:id.clone(),execution_plan_digest,
        source_spec_digest:sha256_serialized(&resolved.spec)?,engine_version:env!("CARGO_PKG_VERSION").to_owned(),
        started_at_unix_ms:started,completed_at_unix_ms:unix_time_ms().max(started),state,
        artifact_manifest:ArtifactManifest{schema_version:ARTIFACT_MANIFEST_SCHEMA_V1.to_owned(),run_id:id,
            output_dir:resolved.spec.output.bundle_root.clone(),
            outputs:if state==RunState::Planned{vec![resolved.native.plan().output_name.clone()]}else{Vec::new()},artifacts:Vec::new()},
        steps:Vec::new(),diagnostics:vec![ExecutionDiagnostic{severity:DiagnosticSeverity::Info,
            code:"svg.build.unexecuted".to_owned(),step_id:None,
            message:"No artifacts were published and no runtime/platform qualification is established; this receipt records planning or cancellation only".to_owned()}],
        toolchain:None,artifact_forest:Some(forest)})
}
fn result(resolved:&ResolvedSvgBuild,manifest:RunManifest,manifest_path:Option<String>,outputs:Vec<String>)->CanonicalExecutionResult {
    CanonicalExecutionResult{plan:resolved.plan.clone(),output_dir:resolved.spec.output.bundle_root.clone(),
        outputs,diagnostics:manifest.diagnostics.iter().map(|value|value.message.clone()).collect(),
        toolchain:None,run_manifest:manifest,manifest_path}
}
fn relative(parent:&Path,value:&str)->Result<PathBuf> {
    let path=Path::new(value);
    ensure!(!path.components().any(|part|part==Component::ParentDir),"svg.build.path: parent traversal is unsupported");
    Ok(if path.is_absolute(){path.to_path_buf()}else{parent.join(path)}.components().filter(|part|*part!=Component::CurDir).collect())
}
fn path_string(path:&Path)->Result<String> { path.to_str().map(str::to_owned).context("svg.build.path: UTF-8 path required") }
