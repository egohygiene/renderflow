use super::*;
use serde_json::{json, Value};

fn request() -> EvaluationRequest {
    EvaluationRequest {
        schema: REQUEST_SCHEMA.into(), enabled: true,
        executable: PathBuf::from("/selected/docling"),
        executable_sha256: "a".repeat(64),
        runtime_lock: RuntimeLock { path: PathBuf::from("/selected/requirements.lock"), sha256: "b".repeat(64) },
        model_root: PathBuf::from("/selected/models"),
        model_manifest: vec![FileSubject { path: "layout/weights.bin".into(), sha256: "c".repeat(64), size_bytes: 4 }],
        timeout_seconds: 10, max_output_bytes: 1024 * 1024,
    }
}

fn document() -> Value {
    let prov = json!([{"page_no":1,"bbox":{"l":72.0,"t":744.0,"r":360.0,"b":710.0,"coord_origin":"BOTTOMLEFT"},"charspan":[0,23]}]);
    json!({
        "schema_name":"DoclingDocument","version":"1.12.0",
        "origin":{"filename":"pilot.pdf","mimetype":"application/pdf","binary_hash":42},
        "pages":{"1":{"page_no":1,"size":{"width":612.0,"height":792.0}}},
        "texts":[{"self_ref":"#/texts/0","label":"title","text":"Renderflow Docling Pilot","prov":prov}],
        "tables":[{"self_ref":"#/tables/0","label":"table","prov":prov,
            "data":{"table_cells":["Item","Count","Alpha","2","Beta","3"].iter().map(|s|json!({"text":s})).collect::<Vec<_>>()}}],
        "pictures":[{"self_ref":"#/pictures/0","label":"picture","prov":prov}],
        "future_upstream_field":{"ignored":"retained upstream, not promoted"}
    })
}

fn project(value: &Value) -> Result<DocumentObservation> {
    projection::project(&serde_json::to_vec(value)?)
}

#[test]
fn original_fixture_is_one_pdf_page_with_authored_text_and_vector_content() {
    let pdf = lopdf::Document::load_mem(FIXTURE).unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
    let text = std::str::from_utf8(FIXTURE).unwrap();
    for required in ["Renderflow Docling Pilot", "(Item)", "(Alpha)", "(Beta)", "120 370 m 200 480 l"] {
        assert!(text.contains(required));
    }
}

#[test]
fn localization_keeps_pointer_page_origin_box_span_and_text_digest() {
    let result = project(&document()).unwrap();
    assert!(result.heading_text_observed && result.table_cell_texts_observed && result.picture_region_observed);
    assert_eq!(result.regions.len(), 3);
    let region = &result.regions[0];
    assert_eq!(region.pointer, "#/texts/0");
    assert_eq!(region.page, 1);
    assert_eq!(region.coordinate_origin, "BOTTOMLEFT");
    assert_eq!(region.bbox_ltrb, [72.0, 744.0, 360.0, 710.0]);
    assert_eq!(region.charspan, Some([0, 23]));
    assert_eq!(region.text_sha256, Some(local::sha256(b"Renderflow Docling Pilot")));
}

#[test]
fn missing_regions_and_expected_content_are_absence_observations() {
    let mut value = document();
    value["texts"][0]["prov"] = json!([]);
    value["tables"][0]["data"]["table_cells"] = json!([{"text":"wrong"}]);
    value["pictures"] = json!([]);
    let result = project(&value).unwrap();
    assert_eq!(result.unlocalized_items, 1);
    assert!(!result.heading_text_observed && !result.table_cell_texts_observed && !result.picture_region_observed);
    assert_eq!(result.regions.len(), 1);
}

#[test]
fn foreign_pages_bad_coordinates_and_rebound_pointers_refuse() {
    for (pointer, replacement) in [
        ("/texts/0/prov/0/page_no", json!(2)),
        ("/texts/0/prov/0/bbox/r", json!(900)),
        ("/texts/0/prov/0/bbox/coord_origin", json!("UNKNOWN")),
        ("/texts/0/self_ref", json!("#/pictures/0")),
        ("/version", json!("2.0.0")),
        ("/origin/filename", json!("another.pdf")),
    ] {
        let mut value = document();
        *value.pointer_mut(pointer).unwrap() = replacement;
        assert!(project(&value).is_err(), "{pointer}");
    }
    assert!(projection::project(br#"{"schema_name":"DoclingDocument","schema_name":"other"}"#).is_err());
}

#[test]
fn disabled_selection_refuses_before_touching_nonexistent_paths() {
    let mut selected = request();
    selected.enabled = false;
    let root = tempfile::tempdir().unwrap();
    let output = root.path().join("must-not-exist");
    assert!(evaluate(&selected, &output, ProcessCancellationToken::new()).is_err());
    assert!(!output.exists());
    assert!(fs::read_dir(root.path()).unwrap().next().is_none());
}

#[cfg(unix)]
#[test]
fn request_refuses_unknown_duplicate_null_paths_and_resource_escalation() {
    let bytes = serde_json::to_vec(&request()).unwrap();
    assert!(EvaluationRequest::from_json(&bytes).is_ok());
    let mut value: Value = serde_json::from_slice(&bytes).unwrap();
    value["unexpected"] = json!(true);
    assert!(EvaluationRequest::from_json(&serde_json::to_vec(&value).unwrap()).is_err());
    for (field, bad) in [
        ("enabled", json!(null)), ("executable", json!("relative")),
        ("timeout_seconds", json!(301)), ("max_output_bytes", json!(JSON_LIMIT + 1)),
        ("executable_sha256", json!("not-a-pin")),
    ] {
        let mut value = serde_json::to_value(request()).unwrap();
        value[field] = bad;
        assert!(EvaluationRequest::from_json(&serde_json::to_vec(&value).unwrap()).is_err(), "{field}");
    }
    let duplicate = String::from_utf8(bytes).unwrap().replacen("\"enabled\":true", "\"enabled\":true,\"enabled\":true", 1);
    assert!(EvaluationRequest::from_json(duplicate.as_bytes()).is_err());
}

#[cfg(unix)]
#[test]
fn model_manifest_refuses_escape_duplicate_and_oversize() {
    for name in ["../escape", "/absolute", "a//b", "a\\b"] {
        let mut selected = request();
        selected.model_manifest[0].path = name.into();
        assert!(selected.validate().is_err());
    }
    let mut selected = request();
    selected.model_manifest.push(selected.model_manifest[0].clone());
    assert!(selected.validate().is_err());
    selected.model_manifest.truncate(1);
    selected.model_manifest[0].size_bytes = MODEL_LIMIT as u64 + 1;
    assert!(selected.validate().is_err());
}

#[test]
fn exact_version_line_is_required_without_guessing_from_other_components() {
    assert!(version_matches(b"Docling version: 2.157.0\nDocling Core version: 2.109.0\n"));
    assert!(!version_matches(b"Docling version: 2.157.1\n"));
    assert!(!version_matches(b"Docling Core version: 2.157.0\n"));
    assert!(!version_matches(b"Docling version: 2.157.0\nDocling version: 2.157.0\n"));
}

#[cfg(unix)]
fn fake_provider(root: &Path, convert_body: &str) -> EvaluationRequest {
    use std::os::unix::fs::PermissionsExt;
    let executable = root.join("docling");
    let script = format!("#!/bin/sh\nif [ \"$2\" = \"--version\" ]; then\n  printf 'Docling version: 2.157.0\\n'\n  exit 0\nfi\n{convert_body}\n");
    fs::write(&executable, script.as_bytes()).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    let lock = root.join("requirements.lock");
    fs::write(&lock, b"synthetic dependency fixture\n").unwrap();
    let models = root.join("models");
    fs::create_dir(&models).unwrap();
    fs::write(models.join("weights.bin"), b"fake").unwrap();
    let mut selected = request();
    selected.executable = executable;
    selected.executable_sha256 = local::sha256(script.as_bytes());
    selected.runtime_lock = RuntimeLock { path: lock, sha256: local::sha256(b"synthetic dependency fixture\n") };
    selected.model_root = models;
    selected.model_manifest = vec![FileSubject { path: "weights.bin".into(), sha256: local::sha256(b"fake"), size_bytes: 4 }];
    selected
}

#[cfg(unix)]
#[test]
fn synthetic_process_failure_retains_bounded_failure_packet_without_qualification() {
    let root = tempfile::tempdir().unwrap();
    let selected = fake_provider(root.path(), "printf 'synthetic failure' >&2\nexit 13");
    let output = root.path().join("failed");
    let report = evaluate(&selected, &output, ProcessCancellationToken::new()).unwrap();
    assert_eq!(report.status, "conversion_failed");
    assert_eq!(report.processes[1].exit_code, Some(13));
    assert!(report.processes[1].stderr_bytes > 0);
    assert!(!report.offline_qualified && !report.runtime_qualified && !report.release_ready);
    assert_eq!(report.peak_rss_bytes, None);
    assert!(report.document.is_none());
    let retained: EvaluationReport = local::parse(&fs::read(output.join("evaluation.json")).unwrap()).unwrap();
    assert_eq!(retained.files.len(), 3);
    assert_eq!(fs::read(selected.model_root.join("weights.bin")).unwrap(), b"fake");
    assert!(evaluate(&selected, &output, ProcessCancellationToken::new()).is_err());
}

#[cfg(unix)]
#[test]
fn synthetic_projection_bundle_binds_original_and_all_published_member_bytes() {
    let root = tempfile::tempdir().unwrap();
    let json = serde_json::to_string(&document()).unwrap();
    let body = format!("while [ \"$#\" -gt 0 ]; do\n  if [ \"$1\" = \"--output-file\" ]; then shift; destination=\"$1\"; fi\n  shift\ndone\nprintf '%s' '{json}' > \"$destination\"");
    let selected = fake_provider(root.path(), &body);
    let output = root.path().join("observed");
    let report = evaluate(&selected, &output, ProcessCancellationToken::new()).unwrap();
    assert_eq!(report.status, "observed_unqualified");
    assert_eq!(report.source.digest().value(), local::sha256(FIXTURE));
    assert!(report.observation.unwrap().heading_text_observed);
    assert_eq!(report.adoption_decision, "defer");
    assert!(!report.runtime_qualified && !report.release_ready);
    assert_eq!(report.files.len(), 4);
    for file in &report.files {
        let bytes = fs::read(output.join(&file.path)).unwrap();
        assert_eq!(bytes.len() as u64, file.size_bytes);
        assert_eq!(local::sha256(&bytes), file.sha256);
    }
}

#[test]
fn fixture_comparison_normalizes_both_coordinate_origins_without_quality_claims() {
    let mut source=document();
    source["tables"][0]["prov"][0]["bbox"]=json!({"l":72,"b":540,"r":312,"t":648,"coord_origin":"BOTTOMLEFT"});
    source["pictures"][0]["prov"][0]["bbox"]=json!({"l":120,"t":312,"r":280,"b":422,"coord_origin":"TOPLEFT"});
    let bytes=serde_json::to_vec(&source).unwrap();
    let result=compare_document(&bytes).unwrap();
    assert_eq!(result.document_sha256,local::sha256(&bytes));
    assert_eq!(result.source_sha256,local::sha256(FIXTURE));
    assert_eq!(result.regions.len(),2);
    assert!(result.regions.iter().all(|r|r.intersection_over_union==1.0));
    assert!(result.review_required&&result.semantic_quality.starts_with("unmeasured"));
    assert!(result.adoption_authority.starts_with("none"));
    source["pictures"][0]["prov"][0]["bbox"]=json!({"l":1,"t":1,"r":2,"b":2,"coord_origin":"TOPLEFT"});
    let shifted=compare_document(&serde_json::to_vec(&source).unwrap()).unwrap();
    assert_eq!(shifted.regions[1].intersection_over_union,0.0);
}
#[test]
fn comparison_keeps_missing_regions_visible() {
    let mut source=document();
    source["tables"][0]["prov"]=json!([]);
    source["pictures"]=json!([]);
    let result=compare_document(&serde_json::to_vec(&source).unwrap()).unwrap();
    assert_eq!(result.table_items,1);
    assert_eq!(result.picture_items,0);
    assert_eq!(result.unlocalized_items,1);
    assert!(result.regions.is_empty());
    assert!(!result.expected_table_cell_texts_observed);
}
