// Copyright 2026 Ego Hygiene
// SPDX-License-Identifier: MIT

use super::*;

fn request(width: f64, height: f64) -> ViewportSettings {
    ViewportSettings {
        width: ViewportDimension { value: width, unit: ViewportUnit::Px },
        height: ViewportDimension { value: height, unit: ViewportUnit::Px },
        source_view_box: None,
        aspect: ViewportAspect::Preserve,
    }
}

fn transform(source: &str, request: &ViewportSettings) -> Result<ViewportRewrite> {
    prepare(source.as_bytes(), request)
}

#[test]
fn exact_unrelated_xml_artwork_and_source_view_box_survive() {
    let source = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg:svg xmlns:svg="http://www.w3.org/2000/svg" xmlns:meta="urn:fixture:metadata" width = '40' height='20' viewBox='-2, -1, 40, 20' id='root' aria-labelledby='label description' preserveAspectRatio="xMinYMin meet">
  <svg:title id="label">Synthetic fixture &amp; attribution</svg:title>
  <svg:desc id="description">Non-square source coordinates.</svg:desc>
  <!-- a greater-than sign in an attribute must not end the opening tag -->
  <svg:path id="shape" d="M-2 -1 L38 -1 L38 19 Z" fill="#123456"/>
  <svg:use href="#shape"/>
</svg:svg>
"##;
    let changed = transform(source, &request(64.0, 64.0))
        .expect("rewrite admitted metadata fixture");
    let expected = source.replace("width = '40'", "width=\"64px\"")
        .replace("height='20'", "height=\"64px\"");
    assert_eq!(changed.bytes, expected.as_bytes());
    assert_eq!(changed.effect.changed_root_attributes, ["width", "height"]);
    assert!(!changed.effect.view_box_supplied);
    assert!(!changed.effect.artwork_coordinates_changed);
    assert!(changed.effect.unrelated_xml_bytes_preserved);
    let text = std::str::from_utf8(&changed.bytes).unwrap();
    let repeated = transform(text, &request(64.0, 64.0))
        .expect("repeat identical viewport selection");
    assert_eq!(repeated.bytes, changed.bytes);
    assert!(repeated.effect.changed_root_attributes.is_empty());
}

#[test]
fn missing_view_box_requires_explicit_source_coordinates_and_handles_self_closing_root() {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" aria-label="greater > inside quote" />"#;
    assert!(transform(source, &request(512.0, 512.0)).is_err());
    let mut selection = request(512.0, 512.0);
    selection.source_view_box = Some([10.0, 20.0, 40.0, 80.0]);
    let transformed = transform(source, &selection).expect("explicit source viewBox");
    assert!(transformed.effect.view_box_supplied);
    let document = roxmltree::Document::parse(std::str::from_utf8(&transformed.bytes).unwrap()).unwrap();
    let root = document.root_element();
    assert_eq!(root.attribute("width"), Some("512px"));
    assert_eq!(root.attribute("height"), Some("512px"));
    assert_eq!(root.attribute("viewBox"), Some("10 20 40 80"));
    assert_eq!(root.attribute("aria-label"), Some("greater > inside quote"));
}

#[test]
fn an_existing_coordinate_system_cannot_be_replaced_by_a_caller_fallback() {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"/>"#;
    let mut selection = request(64.0, 64.0);
    selection.source_view_box = Some([0.0, 0.0, 32.0, 32.0]);
    let error = transform(source, &selection)
        .err().expect("conflicting coordinate assertion must fail");
    assert!(error.to_string().contains("coordinate_system"));
    selection.source_view_box = Some([0.0, 0.0, 40.0, 20.0]);
    let result = transform(source, &selection)
        .expect("matching source assertion");
    assert!(!result.effect.view_box_supplied);
    assert!(std::str::from_utf8(&result.bytes).unwrap().contains(r#"viewBox="0 0 40 20""#));
}

#[test]
fn aspect_changes_are_explicit_and_do_not_rewrite_paths() {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><path id="p" d="M0 0 H40 V20 Z"/></svg>"#;
    let path = r#"<path id="p" d="M0 0 H40 V20 Z"/>"#;
    for (policy, value) in [
        (ViewportAspect::Meet, "xMidYMid meet"),
        (ViewportAspect::Slice, "xMidYMid slice"),
        (ViewportAspect::Stretch, "none"),
    ] {
        let mut selection = request(64.0, 64.0);
        selection.aspect = policy;
        let result = transform(source, &selection).unwrap();
        let text = std::str::from_utf8(&result.bytes).unwrap();
        assert!(text.contains(path));
        let document = roxmltree::Document::parse(text).unwrap();
        assert_eq!(document.root_element().attribute("preserveAspectRatio"), Some(value));
        assert_eq!(result.effect.aspect, policy);
        assert!(!result.effect.artwork_coordinates_changed);
    }
}

#[test]
fn unsupported_units_invalid_dimensions_and_invalid_coordinate_assertions_are_rejected() {
    for value in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-12, 1e9] {
        assert!(ViewportDimension { value, unit: ViewportUnit::Px }.attribute().is_err());
    }
    for unit in ["percent", "%", "em", "vw", "mm"] {
        let value = serde_json::json!({"value": 64.0, "unit": unit});
        assert!(serde_json::from_value::<ViewportDimension>(value).is_err());
    }
    for values in [
        [0.0, 0.0, 0.0, 10.0],
        [0.0, 0.0, 10.0, -1.0],
        [0.0, 0.0, f64::NAN, 10.0],
        [f64::INFINITY, 0.0, 10.0, 10.0],
    ] {
        assert!(validate_view_box(values).is_err());
    }
    assert_eq!(
        ViewportDimension { value: 64.0, unit: ViewportUnit::UserUnits }.attribute().unwrap(),
        "64"
    );
}

#[test]
fn existing_matching_numeric_entity_attributes_keep_their_original_bytes() {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" width='&#54;4px' height='64px' viewBox='0 0 40 20'/>"#;
    let result = transform(source, &request(64.0, 64.0)).unwrap();
    assert_eq!(result.bytes, source.as_bytes());
    assert!(result.effect.changed_root_attributes.is_empty());
}

#[test]
fn malformed_source_geometry_is_refused_before_root_attribute_repairs() {
    for attributes in [
        r#"viewBox="0 0 0 10""#,
        r#"viewBox="0 0 40 -1""#,
        r#"viewBox="0 0 1e309 10""#,
        r#"viewBox="0 0 40 20" width="0" height="20""#,
        r#"viewBox="0 0 40 20" width="40%" height="20""#,
        r#"viewBox="0 0 40 20" width="20mm" height="20""#,
        r#"viewBox="0 0 40 20" preserveAspectRatio="invented""#,
    ] {
        let source = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" {attributes}/>"
        );
        assert!(transform(&source, &request(64.0, 64.0)).is_err(), "{attributes}");
    }
    for child in [
        r#"<path d="M0 0 L1e100 2"/>"#,
        r#"<g transform="translate(1e100)"><path d="M0 0 L1 1"/></g>"#,
        r#"<circle d="M0 0 L1 1" r="2"/>"#,
    ] {
        let source = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 40 20\">{child}</svg>"
        );
        assert!(transform(&source, &request(64.0, 64.0)).is_err(), "{child}");
    }
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"/>"#;
    assert!(transform(source, &request(64.0, 64.0)).is_err());
}

#[test]
fn viewport_request_shapes_and_units_match_the_object_string_contract() {
    let valid = serde_json::json!({
        "width":{"value":64,"unit":"px"},
        "height":{"value":64,"unit":"px"},
        "aspect":"preserve"
    });
    let selected: ViewportSettings = serde_json::from_value(valid.clone()).unwrap();
    selected.validate().unwrap();
    for value in [
        serde_json::json!([{"value":64,"unit":"px"},{"value":64,"unit":"px"}]),
        serde_json::json!({"width":[64,"px"],"height":{"value":64,"unit":"px"}}),
        serde_json::json!({"width":{"value":64,"unit":{"px":null}},"height":{"value":64,"unit":"px"}}),
        serde_json::json!({"width":{"value":64,"unit":"px"},"height":{"value":64,"unit":"px"},"aspect":{"meet":null}}),
        serde_json::json!({"width":{"value":64,"unit":"px"},"height":{"value":64,"unit":"px"},"scale_paths":true}),
    ] {
        assert!(serde_json::from_value::<ViewportSettings>(value).is_err());
    }
    assert!(serde_yaml_ng::from_str::<ViewportDimension>("[64,px]").is_err());
    assert_eq!(serde_json::to_value(selected).unwrap()["width"]["unit"], "px");
}
