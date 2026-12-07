//! Native viewport publication, canonical façade and input-contract controls.
//! All fixtures are independently generated. Native execution is still unqualified.
use std::fs;
use std::path::Path;
use super::{ViewportAspect,ViewportDimension,ViewportSettings,ViewportUnit,SvgOperation,SvgRequest,SvgLimits};
use crate::evidence::{FidelityDeclaration,RunState};
use crate::process::ProcessCancellationToken;

const SOURCE:&str=r##"<svg:svg xmlns:svg="http://www.w3.org/2000/svg" width='40' height='20' viewBox='-2 -1 40 20' role='img' aria-labelledby='title description'>
<svg:title id='title'>Synthetic metadata</svg:title>
<svg:desc id='description'>Independent source with retained IDs and coordinates.</svg:desc>
<svg:path id='mark' d='M-2 -1 H38 V19 H-2 Z' fill='#ff0000'/>
<svg:use href='#mark'/>
</svg:svg>
"##;
fn settings()->ViewportSettings {
    ViewportSettings{width:ViewportDimension{value:64.0,unit:ViewportUnit::Px},
        height:ViewportDimension{value:64.0,unit:ViewportUnit::Px},
        source_view_box:None,aspect:ViewportAspect::Preserve}
}
fn request(input:&Path,settings:ViewportSettings)->SvgRequest {
    SvgRequest{input:input.to_path_buf(),operation:SvgOperation::Viewport{settings},output_name:"output.svg".to_owned()}
}
fn config()->serde_json::Value {
    serde_json::json!({"schema":"renderflow/v2",
        "sources":[{"id":"source.mark","kind":"artifact","path":"master.svg","format":"svg","immutable":true}],
        "targets":{"exact":[{"format":"svg","requirement":"required"}]},
        "execution":{"svg":{"schema":"renderflow.svg-build/v1","operation":{"kind":"viewport",
            "settings":{"width":{"value":64,"unit":"px"},"height":{"value":64,"unit":"px"},"aspect":"preserve"}}}},
        "output":{"bundle_root":"new-output","collision":"error"}})
}

#[test]
fn native_viewport_preserves_source_metadata_and_refuses_output_aliases() {
    let temporary=tempfile::tempdir().unwrap();
    let input=temporary.path().join("source ü.svg");fs::write(&input,SOURCE).unwrap();
    let resolved=super::resolve(request(&input,settings()),SvgLimits::default()).unwrap();
    let effect=resolved.plan().viewport_effect.as_ref().unwrap();
    assert_eq!(effect.changed_root_attributes,["width","height"]);
    assert!(!effect.artwork_coordinates_changed);
    assert!(resolved.plan().provider_profile.contains("roxmltree=0.20.0"));
    assert!(!resolved.plan().provider_profile.contains("resvg="));
    assert!(resolved.plan().raster_geometry.is_none());
    let output=temporary.path().join("new-bundle");
    let manifest=super::execute(&resolved,&output,&ProcessCancellationToken::new()).unwrap();
    assert_eq!(manifest.state,RunState::Complete);
    assert_eq!(manifest.steps[0].capability.as_deref(),Some("svg.viewport.svg"));
    assert_eq!(manifest.steps[0].fidelity,FidelityDeclaration::Lossy);
    assert_eq!(manifest.artifact_manifest.artifacts[1].format,"svg");
    assert!(manifest.artifact_manifest.artifacts[1].validation_evidence.iter()
        .any(|e|e.validator_id=="svg.viewport.inert_derivative"));
    assert!(!manifest.artifact_forest.as_ref().unwrap().execution.as_ref().unwrap().targets[0].source_identity);
    let expected=SOURCE.replace("width='40'","width=\"64px\"").replace("height='20'","height=\"64px\"");
    assert_eq!(fs::read(output.join("output.svg")).unwrap(),expected.as_bytes());
    assert_eq!(fs::read(output.join("source.svg")).unwrap(),SOURCE.as_bytes());
    assert_eq!(fs::read(&input).unwrap(),SOURCE.as_bytes());
    let before=fs::read(output.join("output.svg")).unwrap();
    assert!(super::execute(&resolved,&output,&ProcessCancellationToken::new()).is_err());
    assert_eq!(fs::read(output.join("output.svg")).unwrap(),before);
    for name in ["source.svg","SOURCE.svg","Source.svg","CON.svg","../outside.svg"] {
        let mut selected=request(&input,settings());selected.output_name=name.to_owned();
        assert!(super::resolve(selected,SvgLimits::default()).is_err(),"{name}");
    }
    assert_eq!(fs::read(&input).unwrap(),SOURCE.as_bytes());
}

#[test]
fn equal_bytes_remain_an_explicit_derivative_with_actual_hashes_and_lineage() {
    let temporary=tempfile::tempdir().unwrap();
    let input=temporary.path().join("master.svg");
    let source=SOURCE.replace("width='40'","width='64px'").replace("height='20'","height='64px'");
    fs::write(&input,&source).unwrap();
    let resolved=super::resolve(request(&input,settings()),SvgLimits::default()).unwrap();
    assert!(resolved.plan().viewport_effect.as_ref().unwrap().changed_root_attributes.is_empty());
    let output=temporary.path().join("unchanged-bytes");
    let manifest=super::execute(&resolved,&output,&ProcessCancellationToken::new()).unwrap();
    let source_evidence=&manifest.artifact_manifest.artifacts[0];
    let derivative=&manifest.artifact_manifest.artifacts[1];
    assert_eq!(source_evidence.digest,derivative.digest);
    assert_ne!(source_evidence.artifact_id,derivative.artifact_id);
    assert_eq!(derivative.sources,vec![source_evidence.artifact_id.clone()]);
    assert!(!manifest.artifact_forest.as_ref().unwrap().execution.as_ref().unwrap().targets[0].source_identity);
    assert_eq!(fs::read(output.join("output.svg")).unwrap(),source.as_bytes());
    assert_eq!(fs::read(&input).unwrap(),source.as_bytes());
}

#[test]
fn canonical_sdk_plan_is_native_without_a_format_self_edge_and_execution_is_frozen() {
    use crate::planning::{build,PlanningRequest};
    use crate::sdk::{EngineBuilder,PlanRequest};
    let temporary=tempfile::tempdir().unwrap();
    let root=temporary.path().canonicalize().unwrap();
    let input=root.join("master.svg");fs::write(&input,SOURCE).unwrap();
    let path=root.join("renderflow.json");let mut selected=config();
    fs::write(&path,serde_json::to_vec(&selected).unwrap()).unwrap();
    let engine=EngineBuilder::new().build().unwrap();
    let sdk_plan=engine.plan(PlanRequest::from_path(&path)).unwrap();
    assert_eq!(sdk_plan.targets,["svg"]);
    assert!(sdk_plan.edges.is_empty() && sdk_plan.waves.is_empty());
    let identity=sdk_plan.artifact_forest.as_ref().unwrap().identity.clone();
    let resolved=build::resolve(PlanningRequest::from_path(&path)).unwrap();
    assert!(resolved.is_native() && resolved.graph().is_err());
    let dry=build::execute(resolved,true).unwrap();
    assert_eq!(dry.run_manifest.state,RunState::Planned);
    assert!(dry.run_manifest.artifact_manifest.artifacts.is_empty());
    assert!(!root.join("new-output").exists());
    let resolved=build::resolve(PlanningRequest::from_path(&path)).unwrap();
    selected["execution"]["svg"]["operation"]["settings"]["width"]["value"]=serde_json::json!(128);
    fs::write(&path,serde_json::to_vec(&selected).unwrap()).unwrap();
    let result=build::execute(resolved,false).unwrap();
    assert_eq!(result.run_manifest.artifact_forest.as_ref().unwrap().identity,identity);
    assert_eq!(result.run_manifest.state,RunState::Complete);
    let bytes=fs::read(root.join("new-output/output.svg")).unwrap();
    let document=super::admission::parse_document(&bytes).unwrap();
    assert_eq!(document.root_element().attribute("width"),Some("64px"));
    assert!(root.join("new-output/renderflow-run.json").is_file());
    assert!(root.join("new-output/svg-run.json").is_file());
    assert_eq!(fs::read(&input).unwrap(),SOURCE.as_bytes());
}

#[test]
fn native_viewport_missing_geometry_drift_and_cancellation_are_explicit() {
    let temporary=tempfile::tempdir().unwrap();
    let input=temporary.path().join("master.svg");
    let missing=SOURCE.replace(" viewBox='-2 -1 40 20'","");
    fs::write(&input,&missing).unwrap();
    assert!(super::resolve(request(&input,settings()),SvgLimits::default()).is_err());
    let mut explicit=settings();explicit.source_view_box=Some([-2.0,-1.0,40.0,20.0]);
    let resolved=super::resolve(request(&input,explicit),SvgLimits::default()).unwrap();
    assert!(resolved.plan().viewport_effect.as_ref().unwrap().view_box_supplied);
    let cancelled=ProcessCancellationToken::new();cancelled.cancel();
    let output=temporary.path().join("cancelled");
    assert!(super::execute(&resolved,&output,&cancelled).is_err());assert!(!output.exists());
    fs::write(&input,SOURCE).unwrap();
    let output=temporary.path().join("drifted");
    assert!(super::execute(&resolved,&output,&ProcessCancellationToken::new()).is_err());
    assert!(!output.exists());assert_eq!(fs::read(&input).unwrap(),SOURCE.as_bytes());
}

#[test]
fn viewport_cli_spec_and_schema_keep_the_same_explicit_contract() {
    use clap::Parser;
    assert!(crate::cli::Cli::try_parse_from(["renderflow","svg","viewport","--input","mark.svg",
        "--output-directory","new","--preset","icon-64","--source-view-box=-2,-1,40,20","--aspect","meet"]).is_ok());
    assert!(crate::cli::Cli::try_parse_from(["renderflow","svg","viewport","--input","mark.svg",
        "--output-directory","new","--width","64","--height","64","--aspect","guess"]).is_err());
    let baseline=config();crate::spec::load_spec_str(&baseline.to_string()).unwrap();
    for mutation in [
        serde_json::json!({"type":"format"}),
        serde_json::json!({"type":"sequence"}),
        serde_json::json!({"type":"unknown"}),
    ] {
        let mut candidate=baseline.clone();
        match mutation["type"].as_str().unwrap() {
            "format"=>candidate["targets"]["exact"][0]["format"]=serde_json::json!("png"),
            "sequence"=>candidate["execution"]["svg"]["operation"]["settings"]["width"]=serde_json::json!([64,"px"]),
            _=>candidate["execution"]["svg"]["operation"]["settings"]["scale_paths"]=serde_json::json!(true),
        }
        assert!(crate::spec::load_spec_str(&candidate.to_string()).is_err());
    }
    let schema=crate::spec::json_schema();
    let snapshot:serde_json::Value=serde_json::from_str(include_str!("../../../../../schemas/renderflow-v2.schema.json")).unwrap();
    for name in ["svgRasterSettings","svgViewportDimension","svgViewportSettings","svgExecution"] {
        assert_eq!(schema["$defs"][name],snapshot["$defs"][name],"{name}");
    }
    assert_eq!(schema["$defs"]["executionPolicy"]["properties"]["svg"],snapshot["$defs"]["executionPolicy"]["properties"]["svg"]);
    let rule=|value:&serde_json::Value|value["allOf"].as_array().unwrap().iter()
        .find(|rule|rule.pointer("/if/properties/execution/properties/svg/type").is_some()).unwrap().clone();
    assert_eq!(rule(&schema),rule(&snapshot));
}
