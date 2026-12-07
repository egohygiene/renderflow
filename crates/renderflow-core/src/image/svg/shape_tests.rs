//! Closed request shapes must agree with the object/string JSON Schema surface.
use super::{RasterFit, RasterSettings, SvgBuildPolicy};

#[test]
fn svg_requests_refuse_positional_sequences_and_object_form_unit_enums() {
    let settings = serde_json::json!({"width":20,"height":20});
    let selected: RasterSettings = serde_json::from_value(settings.clone()).unwrap();
    selected.validate().unwrap();
    let policy = serde_json::json!({"schema":"renderflow.svg-build/v1","operation":{"kind":"raster","settings":settings}});
    serde_json::from_value::<SvgBuildPolicy>(policy.clone()).unwrap().validate().unwrap();
    for value in [
        serde_json::json!([20,20]),
        serde_json::json!({"width":20,"height":20,"unexpected":true}),
        serde_json::json!({"width":20,"height":20,"fit":{"contain":null}}),
    ] {
        assert!(serde_json::from_value::<RasterSettings>(value).is_err());
    }
    for value in [
        serde_json::json!(["renderflow.svg-build/v1",{"kind":"raster","settings":{"width":20,"height":20}}]),
        serde_json::json!({"schema":"renderflow.svg-build/v1","operation":{"kind":"raster","settings":[20,20]}}),
        serde_json::json!({"schema":"renderflow.svg-build/v1","operation":{"kind":"raster","settings":{"width":20,"height":20}},"unexpected":true}),
    ] {
        assert!(serde_json::from_value::<SvgBuildPolicy>(value).is_err());
    }
    assert!(serde_json::from_value::<RasterFit>(serde_json::json!({"contain":null})).is_err());
    assert!(serde_yaml_ng::from_str::<RasterSettings>("[20,20]").is_err());
    assert!(serde_yaml_ng::from_str::<SvgBuildPolicy>("[renderflow.svg-build/v1, {operation: raster}]").is_err());
    let encoded = serde_json::to_value(&selected).unwrap();
    assert!(encoded.is_object());
    assert_eq!(encoded["fit"], "contain");
}

#[test]
fn invalid_miter_limits_and_negative_focal_radii_are_not_normalized_by_providers() {
    let path = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L2 2" stroke="#000000" stroke-miterlimit="0.5"/></svg>"##;
    assert!(super::admission::parse_document(path.as_bytes()).is_err());
    let gradient = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><defs><radialGradient id="g" fr="-1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#000000"/></radialGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##;
    assert!(super::admission::parse_document(gradient.as_bytes()).is_err());
    let valid = path.replace("stroke-miterlimit=\"0.5\"", "stroke-miterlimit=\"1\"");
    super::admission::parse_document(valid.as_bytes()).unwrap();
}
