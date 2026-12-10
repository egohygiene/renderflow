//! Independent generated SVG/PNG and native publication controls.
//! Authored for #531; execution and provider qualification remain separate.

use std::fs;
use std::io::{BufReader, Cursor};
use std::path::Path;

use super::admission::{inspect_document, parse_document};
use super::build::{execute, resolve, SvgLimits, SvgRequest};
use super::{raster, RasterFit, RasterSettings, SvgOperation};
use crate::evidence::{ArtifactRole, RunState, RUN_MANIFEST_SCHEMA_V1};
use crate::process::ProcessCancellationToken;

const RED: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect x="0" y="0" width="40" height="20" fill="#ff0000"/></svg>"##;

fn settings(fit: RasterFit, background: &str) -> RasterSettings {
    RasterSettings {
        width: 20,
        height: 20,
        fit,
        background: background.to_owned(),
        dpi: 96,
        metadata: std::collections::BTreeMap::new(),
    }
}

fn render(source: &[u8], settings: &RasterSettings) -> Vec<u8> {
    let geometry = raster::plan(source, settings).expect("plan generated fixture");
    raster::render(source, settings, &geometry, &ProcessCancellationToken::new())
        .expect("render generated fixture")
}

fn pixels(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(BufReader::new(Cursor::new(bytes)));
    let mut reader = decoder.read_info().expect("decode actual PNG header");
    let length = reader.output_buffer_size().expect("bounded decoded pixels");
    let mut rgba = vec![0; length];
    let frame = reader.next_frame(&mut rgba).expect("decode actual PNG frame");
    assert_eq!(frame.color_type, png::ColorType::Rgba);
    assert_eq!(frame.bit_depth, png::BitDepth::Eight);
    assert_eq!(frame.buffer_size(), rgba.len());
    reader.finish().expect("read complete PNG");
    (frame.width, frame.height, rgba)
}

fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> &[u8] {
    let index = ((y * width + x) * 4) as usize;
    &rgba[index..index + 4]
}

fn request(input: &Path, settings: RasterSettings) -> SvgRequest {
    SvgRequest {
        input: input.to_path_buf(),
        operation: SvgOperation::Raster { settings },
        output_name: "social.png".to_owned(),
    }
}

#[test]
fn actual_non_square_raster_fit_has_expected_geometry_and_alpha() {
    let contain = settings(RasterFit::Contain, "transparent");
    let geometry = raster::plan(RED, &contain).unwrap();
    assert_eq!((geometry.source_width, geometry.source_height), (40.0, 20.0));
    assert_eq!((geometry.scale_x, geometry.scale_y), (0.5, 0.5));
    assert_eq!((geometry.translate_x, geometry.translate_y), (0.0, 5.0));
    let bytes = render(RED, &contain);
    raster::validate_output(&bytes, &contain).expect("canonical actual output");
    let (width, height, rgba) = pixels(&bytes);
    assert_eq!((width, height), (20, 20));
    assert_eq!(pixel(&rgba, width, 10, 10), &[255, 0, 0, 255]);
    assert_eq!(pixel(&rgba, width, 1, 1), &[0, 0, 0, 0]);

    let opaque = settings(RasterFit::Contain, "#112233");
    let (width, _, rgba) = pixels(&render(RED, &opaque));
    assert_eq!(pixel(&rgba, width, 1, 1), &[17, 34, 51, 255]);

    let cover = settings(RasterFit::Cover, "transparent");
    let geometry = raster::plan(RED, &cover).unwrap();
    assert_eq!((geometry.scale_x, geometry.scale_y), (1.0, 1.0));
    assert_eq!((geometry.translate_x, geometry.translate_y), (-10.0, 0.0));
    let (width, _, rgba) = pixels(&render(RED, &cover));
    assert_eq!(pixel(&rgba, width, 1, 1), &[255, 0, 0, 255]);

    let stretch = settings(RasterFit::Stretch, "transparent");
    let geometry = raster::plan(RED, &stretch).unwrap();
    assert_eq!((geometry.scale_x, geometry.scale_y), (0.5, 1.0));
    let (width, _, rgba) = pixels(&render(RED, &stretch));
    assert_eq!(pixel(&rgba, width, 1, 1), &[255, 0, 0, 255]);
}

#[test]
fn nonzero_view_box_and_explicit_px_dimensions_keep_actual_artwork() {
    for source in [
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="10 20 40 20"><rect x="10" y="20" width="40" height="20" fill="#ff0000"/></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="80px" height="40px" viewBox="0 0 40 20"><rect width="40" height="20" fill="#ff0000"/></svg>"##,
    ] {
        let (width, height, rgba) = pixels(&render(source.as_bytes(), &settings(RasterFit::Contain, "transparent")));
        assert_eq!((width, height), (20, 20));
        assert_eq!(pixel(&rgba, width, 10, 10), &[255, 0, 0, 255]);
        assert_eq!(pixel(&rgba, width, 1, 1), &[0, 0, 0, 0]);
    }
}

#[test]
fn caller_metadata_dpi_and_repeated_bytes_are_part_of_canonical_output() {
    let mut selected = settings(RasterFit::Contain, "transparent");
    selected.dpi = 300;
    selected.metadata.insert("Title".to_owned(), "Generated red rectangle — Grüße".to_owned());
    selected.metadata.insert("Author".to_owned(), "Synthetic MIT fixture".to_owned());
    let first = render(RED, &selected);
    let second = render(RED, &selected);
    assert_eq!(first, second, "same source and settings must produce identical actual PNG bytes");
    let decoder = png::Decoder::new(BufReader::new(Cursor::new(&first)));
    let reader = decoder.read_info().unwrap();
    let info = reader.info();
    let dimensions = info.pixel_dims.as_ref().expect("actual pHYs chunk");
    assert_eq!(dimensions.xppu, 11_811);
    assert_eq!(dimensions.yppu, 11_811);
    assert_eq!(dimensions.unit, png::Unit::Meter);
    assert!(info.srgb.is_some());
    assert!(info.utf8_text.iter().any(|chunk| {
        chunk.keyword == "Title" && chunk.get_text().is_ok_and(|text| text == "Generated red rectangle — Grüße")
    }));
    raster::validate_output(&first, &selected).unwrap();
    let mut changed = selected.clone();
    changed.dpi = 96;
    assert!(raster::validate_output(&first, &changed).is_err());
    changed = selected.clone();
    changed.metadata.insert("Title".to_owned(), "Different caller title".to_owned());
    assert!(raster::validate_output(&first, &changed).is_err());
    assert!(raster::validate_output(b"not a PNG", &selected).is_err());
}

#[test]
fn caller_metadata_unicode_byte_bounds_and_control_refusals_match_the_contract() {
    let mut selected = settings(RasterFit::Contain, "transparent");
    let boundary = "é".repeat(2048);
    assert_eq!(boundary.len(), 4096);
    let schema = crate::spec::json_schema();
    for key in ["Author", "Copyright", "Description", "Title"] {
        selected.metadata.clear();
        selected.metadata.insert(key.to_owned(), boundary.clone());
        selected
            .validate()
            .expect("4096-byte Unicode metadata remains supported");
        selected
            .metadata
            .insert(key.to_owned(), format!("{boundary}a"));
        assert!(
            selected.validate().is_err(),
            "4097 UTF-8 bytes must refuse for {key}"
        );
        selected
            .metadata
            .insert(key.to_owned(), "Grüße — 🌿\u{2028}source".to_owned());
        selected
            .validate()
            .expect("Unicode letters, symbols and a line separator remain supported");
        for codepoint in (0..=0x1f).chain(0x7f..=0x9f) {
            let control = char::from_u32(codepoint).unwrap();
            for value in [format!("before{control}after"), format!("before{control}")] {
                selected.metadata.insert(key.to_owned(), value);
                assert!(
                    selected.validate().is_err(),
                    "U+{codepoint:04X} must refuse anywhere in {key}, including at the end"
                );
            }
        }
        assert_eq!(
            schema["$defs"]["svgRasterSettings"]["properties"]["metadata"]["properties"][key]
                ["not"]["pattern"],
            r"[\u0000-\u001F\u007F-\u009F]",
            "the declared metadata filter must exclude C0 and C1 controls anywhere in {key}"
        );
    }
}

#[test]
fn unsafe_resources_invalid_geometry_and_unsupported_raster_features_are_explicit() {
    for source in [
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><script/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><foreignObject/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><image href="https://example.invalid/image.png"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><image href="../local.png"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><style/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L1e309 2"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 0 10"/>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10%" height="10"/>"#,
        r#"<!DOCTYPE svg [<!ENTITY injected "text">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#,
    ] {
        assert!(parse_document(source.as_bytes()).is_err(), "{source}");
    }
    let linked = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" aria-labelledby="title"><title id="title">Synthetic mark</title><path id="mark" d="M0 0 H5 V5 Z"/><use href="#mark"/></svg>"##;
    let document = parse_document(linked).expect("safe references remain available to viewport derivatives");
    assert_eq!(inspect_document(&document).unwrap().view_box, Some([0.0, 0.0, 10.0, 10.0]));
    assert!(raster::plan(linked, &settings(RasterFit::Contain, "transparent")).is_err());
    for source in [
        br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.as_slice(),
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" viewBox="0 0 40 20"/>"#.as_slice(),
    ] {
        assert!(raster::plan(source, &settings(RasterFit::Contain, "transparent")).is_err());
    }
}

#[test]
fn native_publication_preserves_source_and_never_clobbers_existing_bundle() {
    let temporary = tempfile::tempdir().unwrap();
    let input = temporary.path().join("generated.svg");
    fs::write(&input, RED).unwrap();
    let selected = settings(RasterFit::Contain, "transparent");
    let resolved = resolve(request(&input, selected.clone()), SvgLimits::default()).unwrap();
    assert!(!resolved.plan().runtime_qualified);
    assert!(resolved.plan().review_required);
    let before_intent = resolved.plan().intent_sha256.clone();
    let mut changed = selected.clone();
    changed.metadata.insert("Title".to_owned(), "Different intent".to_owned());
    let changed = resolve(request(&input, changed), SvgLimits::default()).unwrap();
    assert_ne!(before_intent, changed.plan().intent_sha256);

    let output = temporary.path().join("new-bundle");
    let manifest = execute(&resolved, &output, &ProcessCancellationToken::new()).unwrap();
    assert_eq!(manifest.schema_version, RUN_MANIFEST_SCHEMA_V1);
    assert_eq!(manifest.state, RunState::Complete);
    assert_eq!(manifest.artifact_manifest.outputs, ["social.png"]);
    assert_eq!(manifest.artifact_manifest.artifacts.len(), 2);
    assert_eq!(manifest.artifact_manifest.artifacts[0].lifecycle, ArtifactRole::Source);
    assert_eq!(manifest.artifact_manifest.artifacts[1].lifecycle, ArtifactRole::Terminal);
    assert_eq!(manifest.steps.len(), 1);
    assert_eq!(manifest.steps[0].provider.as_deref(),Some(super::SVG_TOOL_ID));
    assert!(resolved.plan().provider_profile.contains("resvg=0.48.1"));
    let observed = manifest.artifact_forest.as_ref().unwrap().execution.as_ref().unwrap();
    assert!(!observed.targets[0].source_identity);
    assert_eq!(fs::read(&input).unwrap(), RED);
    assert_eq!(fs::read(output.join("source.svg")).unwrap(), RED);
    raster::validate_output(&fs::read(output.join("social.png")).unwrap(), &selected).unwrap();
    let receipt = fs::read(output.join("svg-run.json")).unwrap();
    let parsed: crate::evidence::RunManifest = serde_json::from_slice(&receipt).unwrap();
    assert_eq!(parsed.run_id, manifest.run_id);
    let output_before = fs::read(output.join("social.png")).unwrap();
    assert!(execute(&resolved, &output, &ProcessCancellationToken::new()).is_err());
    assert_eq!(fs::read(output.join("social.png")).unwrap(), output_before);
    assert_eq!(fs::read(output.join("svg-run.json")).unwrap(), receipt);
    assert_eq!(fs::read(&input).unwrap(), RED);
}

#[test]
fn source_drift_cancellation_and_output_budget_refuse_before_publication() {
    let temporary = tempfile::tempdir().unwrap();
    let input = temporary.path().join("source.svg");
    fs::write(&input, RED).unwrap();
    let selected = settings(RasterFit::Contain, "transparent");
    let resolved = resolve(request(&input, selected.clone()), SvgLimits::default()).unwrap();
    let cancelled = ProcessCancellationToken::new();
    cancelled.cancel();
    let output = temporary.path().join("cancelled");
    assert!(execute(&resolved, &output, &cancelled).is_err());
    assert!(!output.exists());

    let limited = resolve(request(&input, selected), SvgLimits {
        max_output_bytes: 1,
        ..SvgLimits::default()
    }).unwrap();
    let output = temporary.path().join("too-small");
    assert!(execute(&limited, &output, &ProcessCancellationToken::new()).is_err());
    assert!(!output.exists());
    assert_eq!(fs::read(&input).unwrap(), RED);

    let changed = String::from_utf8(RED.to_vec()).unwrap().replace("#ff0000", "#112233");
    fs::write(&input, changed.as_bytes()).unwrap();
    let output = temporary.path().join("drifted");
    assert!(execute(&resolved, &output, &ProcessCancellationToken::new()).is_err());
    assert!(!output.exists());
    assert_eq!(fs::read(&input).unwrap(), changed.as_bytes());
}

#[test]
fn renderer_precision_hazards_are_refused_before_provider_fallback() {
    for source in [
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="0.000001" height="0.000001" viewBox="0 0 0.000001 0.000001"><g transform="scale(1e-8)"><rect width="100" height="100" fill="#ff0000"/></g></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><g transform="scale(10000000) scale(10000000) scale(10000000) scale(10000000) scale(10000000) scale(10000000)"><rect width="1" height="1" fill="#ff0000"/></g></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="9000000 9000000 1 1"><rect x="9000000.25" y="9000000.25" width="0.5" height="0.5" fill="#ff0000"/></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="10000000 10000000 0.000001 0.000001"><rect x="10000000" y="10000000" width="0.000001" height="0.000001" fill="#ff0000"/></svg>"##,
    ] {
        assert!(raster::plan(source.as_bytes(), &settings(RasterFit::Contain, "transparent")).is_err());
    }
}

#[test]
fn element_placement_and_indirect_fragment_cycles_are_refused() {
    for source in [
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><title><rect width="10" height="10"/></title></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"><circle r="4"/></rect></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><g id="a"><use href="#a"/></g></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g></svg>"##,
    ] { assert!(parse_document(source.as_bytes()).is_err(),"{source}"); }
}

#[test]
fn canonical_config_and_sdk_use_one_frozen_native_build() {
    use crate::planning::{build,PlanningRequest};
    let temporary=tempfile::tempdir().unwrap();
    let root=temporary.path().canonicalize().unwrap();
    let input=root.join("space ü.svg");fs::write(&input,RED).unwrap();
    let config=root.join("renderflow.json");
    let mut spec=serde_json::json!({
        "schema":"renderflow/v2","sources":[{"id":"source.mark","kind":"artifact","path":"space ü.svg","format":"svg"}],
        "targets":{"exact":[{"format":"png"}]},"execution":{"svg":{"schema":"renderflow.svg-build/v1",
            "operation":{"kind":"raster","settings":{"width":20,"height":20}}}},
        "output":{"bundle_root":"new-output"}
    });
    fs::write(&config,serde_json::to_vec(&spec).unwrap()).unwrap();
    let resolved=build::resolve(PlanningRequest::from_path(&config)).unwrap();
    assert!(resolved.is_native());assert!(resolved.graph().is_err());
    let plan_identity=resolved.plan().artifact_forest.as_ref().unwrap().identity.clone();
    let dry_run=build::execute(resolved,true).unwrap();
    assert_eq!(dry_run.run_manifest.state,RunState::Planned);
    assert!(dry_run.run_manifest.artifact_manifest.artifacts.is_empty());
    assert!(!root.join("new-output").exists());
    assert_eq!(fs::read(&input).unwrap(),RED);
    let resolved=build::resolve(PlanningRequest::from_path(&config)).unwrap();
    // Config is not reloaded during execution of the frozen resolved build.
    spec["execution"]["svg"]["operation"]["settings"]["width"]=serde_json::json!(1);
    fs::write(&config,serde_json::to_vec(&spec).unwrap()).unwrap();
    let result=build::execute(resolved,false).unwrap();
    assert_eq!(result.run_manifest.state,RunState::Complete);
    assert_eq!(result.run_manifest.artifact_forest.as_ref().unwrap().identity,plan_identity);
    assert!(root.join("new-output/renderflow-run.json").is_file());
    assert!(root.join("new-output/svg-run.json").is_file());
    let (width,height,_)=pixels(&fs::read(root.join("new-output/output.png")).unwrap());
    assert_eq!((width,height),(20,20));
    assert_eq!(fs::read(&input).unwrap(),RED);
}
#[test]
fn native_policy_and_cli_refuse_ignored_controls_or_ambiguous_settings() {
    use clap::Parser;
    assert!(crate::cli::Cli::try_parse_from(["renderflow","svg","raster","--input","mark.svg",
        "--output-directory","out","--width","20","--height","20","--fit","contain"]).is_ok());
    assert!(crate::cli::Cli::try_parse_from(["renderflow","svg","raster","--input","mark.svg",
        "--output-directory","out","--fit","mystery"]).is_err());
    let baseline=serde_json::json!({
        "schema":"renderflow/v2","sources":[{"id":"mark","path":"mark.svg","format":"svg"}],
        "targets":{"exact":[{"format":"png"}]},"execution":{"svg":{"schema":"renderflow.svg-build/v1",
            "operation":{"kind":"raster","settings":{"width":20,"height":20}}}}
    });
    assert!(crate::spec::load_spec_str(&baseline.to_string()).is_ok());
    for mutation in [
        serde_json::json!({"field":"retry_policy","value":"ignored"}),
        serde_json::json!({"field":"minimum_fidelity","value":0.9}),
        serde_json::json!({"field":"reject_loss_classes","value":["lossy"]}),
        serde_json::json!({"field":"tools","value":{"deny":[super::SVG_TOOL_ID]}}),
    ] {
        let mut candidate=baseline.clone();
        candidate["execution"][mutation["field"].as_str().unwrap()]=mutation["value"].clone();
        assert!(crate::spec::load_spec_str(&candidate.to_string()).is_err(),"{mutation}");
    }
    let mut candidate=baseline.clone();
    candidate["targets"]["exact"][0]["format"]=serde_json::json!("svg");
    assert!(crate::spec::load_spec_str(&candidate.to_string()).is_err());
    candidate=baseline;
    candidate["execution"]["svg"]["operation"]["settings"]["unexpected"]=serde_json::json!(true);
    assert!(crate::spec::load_spec_str(&candidate.to_string()).is_err());
}

#[test]
fn local_and_nested_translation_precision_is_relative_to_source_extent() {
    for source in [
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="9000000 9000000 1 1"><g transform="translate(9000000.25 9000000.25)"><rect width="0.5" height="0.5" fill="#ff0000"/></g></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="9000000 9000000 1 1"><g transform="translate(9000000 9000000)"><g transform="translate(0.25 0.25)"><rect width="0.5" height="0.5" fill="#ff0000"/></g></g></svg>"##,
    ] {
        assert!(raster::plan(source.as_bytes(),&settings(RasterFit::Contain,"transparent")).is_err());
    }
    let ordinary=br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><g transform="translate(0.25 0.25)"><g transform="translate(0.5 0.5)"><rect width="20" height="10" fill="#ff0000"/></g></g></svg>"##;
    assert!(raster::plan(ordinary,&settings(RasterFit::Contain,"transparent")).is_ok());
}

#[test]
fn implicit_view_box_mapping_refuses_large_origin_arithmetic_cancellation() {
    let source=br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="9000000 9000000 3 3"><rect x="9000001" y="9000001" width="1" height="1" fill="#ff0000"/></svg>"##;
    assert!(raster::plan(source,&settings(RasterFit::Contain,"transparent")).is_err());
    // The magnitude budget is relative to each axis, so centered tiny and
    // asymmetric source viewports are not rejected merely for their scale.
    for source in [
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 0.000001 0.000001"><rect width="0.000001" height="0.000001" fill="#ff0000"/></svg>"##.as_slice(),
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1"><rect width="1000" height="1" fill="#ff0000"/></svg>"##.as_slice(),
    ] { assert!(raster::plan(source,&settings(RasterFit::Contain,"transparent")).is_ok()); }
}

#[test]
fn independent_linear_gradient_renders_distinct_source_bound_colors() {
    let source=br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><defs><linearGradient id="paint"><stop offset="0" stop-color="#ff0000"/><stop offset="100%" stop-color="#0000ff"/></linearGradient></defs><rect width="40" height="20" fill="url(#paint)"/></svg>"##;
    let selected=settings(RasterFit::Stretch,"transparent");
    let png=render(source,&selected);
    let (width,_,rgba)=pixels(&png);
    let left=pixel(&rgba,width,1,10);let right=pixel(&rgba,width,18,10);
    assert!(left[0]>left[2]&&right[2]>right[0]);
    assert_eq!((left[3],right[3]),(255,255));
    let doc=parse_document(source).unwrap();
    assert!(inspect_document(&doc).is_ok());
}
#[test]
fn unsupported_gradient_inheritance_units_and_collapsed_endpoints_refuse() {
    for attributes in [
        "gradientUnits='userSpaceOnUse'","gradientTransform='rotate(45)'",
        "spreadMethod='repeat'","x1='1' x2='1'","x2='101%'","href='#other'",
    ] {
        let source=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 20'><defs><linearGradient id='paint' {attributes}><stop offset='0' stop-color='#ff0000'/><stop offset='1' stop-color='#0000ff'/></linearGradient></defs><rect width='40' height='20' fill='url(#paint)'/></svg>");
        assert!(raster::plan(source.as_bytes(),&settings(RasterFit::Contain,"transparent")).is_err(),"{attributes}");
    }
}

#[test]
fn orphan_gradient_stops_do_not_silently_disappear_from_raster_admission() {
    let source=br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><stop offset="0" stop-color="#ff0000"/><rect width="40" height="20" fill="#0000ff"/></svg>"##;
    assert!(raster::plan(source,&settings(RasterFit::Contain,"transparent")).is_err());
}
