//! Shared inert SVG admission. It never renders, opens resources or rewrites bytes.
use std::collections::{BTreeMap, BTreeSet};
use anyhow::{ensure, Context, Result};
use roxmltree::Document;
use serde::{Deserialize, Serialize};

pub const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_NODES: usize = 16_384;
const MAX_DEPTH: usize = 16;
const MAX_NUMBER: f64 = 10_000_000.0;
const SVG_NS: &str = "http://www.w3.org/2000/svg";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RootGeometry {
    pub view_box: Option<[f64; 4]>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub preserve_aspect_ratio: Option<String>,
}

pub fn parse_document(bytes: &[u8]) -> Result<Document<'_>> {
    ensure!(!bytes.is_empty() && bytes.len() <= MAX_INPUT_BYTES,
        "svg.admission.bytes: SVG must contain 1..4194304 bytes");
    let text = std::str::from_utf8(bytes).context("svg.admission.utf8: SVG must be UTF-8")?;
    ensure!(!text.contains("<!DOCTYPE") && !text.contains("<!ENTITY"),
        "svg.admission.entities: DTD/entity declarations are unsupported");
    let document = Document::parse(text).context("svg.admission.xml: invalid SVG XML")?;
    let root = document.root_element();
    ensure!(root.tag_name().name() == "svg" && root.tag_name().namespace() == Some(SVG_NS),
        "svg.admission.root: standard SVG root namespace is required");
    ensure!(document.descendants().count() <= MAX_NODES,
        "svg.admission.nodes: SVG exceeds 16384 XML nodes");
    let mut ids = BTreeMap::new();
    let mut references = Vec::new();
    let mut inheritance = BTreeMap::<String, Vec<String>>::new();
    let mut segments = 0usize;
    for node in document.descendants() {
        ensure!(!node.is_pi(), "svg.admission.processing: processing instructions are unsupported");
        if node.is_text() {
            let value = node.text().unwrap_or_default();
            let descriptive = node.parent_element().is_some_and(|parent|
                matches!(parent.tag_name().name(), "title" | "desc"));
            ensure!(value.len() <= 65_536 && (descriptive || value.trim().is_empty()),
                "svg.admission.text: only bounded title/desc text is supported; outline graphical text");
        }
        if !node.is_element() { continue; }
        let tag = node.tag_name().name();
        ensure!(node.tag_name().namespace() == Some(SVG_NS) && matches!(tag,
            "svg" | "g" | "path" | "rect" | "circle" | "ellipse" | "line" |
            "polyline" | "polygon" | "defs" | "linearGradient" | "radialGradient" |
            "stop" | "clipPath" | "use" | "title" | "desc"),
            "svg.admission.element: unsupported SVG element; scripts, CSS, images, fonts, masks and filters are unavailable");
        ensure!(node == root || tag != "svg", "svg.admission.viewport: nested SVG viewports are unsupported");
        if let Some(parent)=node.parent_element() {
            let parent=parent.tag_name().name();
            let allowed=match parent {
                "svg"|"g"|"defs"=>true,
                "linearGradient"|"radialGradient"=>matches!(tag,"stop"|"title"|"desc"),
                "clipPath"=>matches!(tag,"g"|"path"|"rect"|"circle"|"ellipse"|"line"|"polyline"|"polygon"|"use"|"title"|"desc"),
                "title"|"desc"=>false,
                _=>matches!(tag,"title"|"desc"),
            };
            ensure!(allowed,"svg.admission.structure: unsupported {tag} child of {parent}");
        }

        ensure!(node.ancestors().filter(roxmltree::Node::is_element).count() <= MAX_DEPTH,
            "svg.admission.depth: SVG exceeds 16 element levels");
        if let Some(id) = node.attribute("id") {
            ensure!(valid_id(id) && ids.insert(id.to_owned(), tag.to_owned()).is_none(),
                "svg.admission.id: IDs must be unique bounded identifiers");
        }
        for attribute in node.attributes() {
            let name = attribute.name();
            let value = attribute.value();
            ensure!(value.len() <= 262_144 && !value.chars().any(char::is_control),
                "svg.admission.attribute: attribute exceeds bounds or contains controls");
            let namespace = attribute.namespace();
            ensure!(namespace.is_none() || (namespace == Some(XLINK_NS) && name == "href")
                || (namespace == Some("http://www.w3.org/XML/1998/namespace") && name == "lang"),
                "svg.admission.namespace: unsupported namespaced attribute");
            ensure!(allowed_attribute(tag, name), "svg.admission.attribute: unsupported {tag} attribute {name}");
            match name {
                "id" => {}
                "role" => ensure!(matches!(value, "img" | "presentation" | "none"),
                    "svg.admission.role: unsupported accessibility role"),
                "aria-label" => ensure!(!value.trim().is_empty() && value.len() <= 4096,
                    "svg.admission.accessibility: aria-label must be bounded and nonempty"),
                "aria-labelledby" | "aria-describedby" => {
                    let values = value.split_ascii_whitespace().collect::<Vec<_>>();
                    ensure!(!values.is_empty() && values.len() <= 32, "svg.admission.accessibility: invalid ID list");
                    for id in values { references.push((id.to_owned(), "description")); }
                }
                "lang" => ensure!(!value.is_empty() && value.len() <= 64
                    && value.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
                    "svg.admission.language: unsupported language tag"),
                "version" => ensure!(matches!(value, "1.0" | "1.1" | "2.0"), "svg.admission.version: unsupported SVG version"),
                "viewBox" => { view_box(value)?; }
                "preserveAspectRatio" => { aspect_ratio(value)?; }
                "fill" | "stroke" => {
                    if value.starts_with("url(") {
                        references.push((fragment_url(value)?.to_owned(), "paint"));
                    } else { ensure!(color(value), "svg.admission.paint: use hex paint, none or an internal gradient"); }
                }
                "clip-path" => references.push((fragment_url(value)?.to_owned(), "clip")),
                "href" => {
                    ensure!(matches!(tag, "use" | "linearGradient" | "radialGradient"),
                        "svg.admission.href: href is unavailable for this element");
                    let id = value.strip_prefix('#').filter(|id| valid_id(id))
                        .context("svg.admission.resource: only local fragment references are supported")?;
                    references.push((id.to_owned(), if tag == "use" { "use" } else { "paint" }));
                    for owner in node.ancestors().filter(roxmltree::Node::is_element).filter_map(|owner|owner.attribute("id")) {
                        inheritance.entry(owner.to_owned()).or_default().push(id.to_owned());
                    }
                }
                "d" => {
                    for part in svgtypes::PathParser::from(value) {
                        bounded_segment(part.context("svg.admission.path: malformed path command")?)?;
                        segments = segments.saturating_add(1);
                        ensure!(segments <= 65_536, "svg.admission.paths: excessive path segments");
                    }
                }
                "points" => {
                    let numbers = number_list(value, 131_072)?;
                    ensure!(!numbers.is_empty() && numbers.len() % 2 == 0,
                        "svg.admission.points: expected complete coordinate pairs");
                    segments = segments.saturating_add(numbers.len() / 2);
                    ensure!(segments <= 65_536, "svg.admission.paths: excessive coordinate pairs");
                }
                "transform" | "gradientTransform" => {
                    let mut count = 0;
                    for part in svgtypes::TransformListParser::from(value) {
                        bounded_transform(part.context("svg.admission.transform: malformed transform")?)?;
                        count += 1;
                        ensure!(count <= 256, "svg.admission.transform: excessive transforms");
                    }
                    ensure!(count > 0, "svg.admission.transform: empty transform");
                }
                "fill-rule" | "clip-rule" => ensure!(matches!(value, "nonzero" | "evenodd"), "svg.admission.rule: unsupported fill rule"),
                "stroke-linecap" => ensure!(matches!(value, "butt" | "round" | "square"), "svg.admission.stroke: unsupported line cap"),
                "stroke-linejoin" => ensure!(matches!(value, "miter" | "round" | "bevel"), "svg.admission.stroke: unsupported line join"),
                "gradientUnits" | "clipPathUnits" => ensure!(matches!(value, "userSpaceOnUse" | "objectBoundingBox"), "svg.admission.units: unsupported coordinate units"),
                "spreadMethod" => ensure!(matches!(value, "pad" | "reflect" | "repeat"), "svg.admission.gradient: unsupported spread method"),
                "stop-color" => ensure!(color(value) && value != "none", "svg.admission.gradient: stop-color requires hex"),
                "opacity" | "fill-opacity" | "stroke-opacity" | "stop-opacity" => {
                    let value = scalar(value)?; ensure!((0.0..=1.0).contains(&value), "svg.admission.opacity: opacity must be 0..1");
                }
                "stroke-miterlimit" => ensure!(scalar(value)? >= 1.0,
                    "svg.admission.stroke: stroke-miterlimit must be at least one"),
                "offset" => {
                    let value = if let Some(value) = value.strip_suffix('%') { scalar(value)? / 100.0 } else { scalar(value)? };
                    ensure!((0.0..=1.0).contains(&value), "svg.admission.gradient: stop offset must be 0..1 or0..100%");
                }
                _ => {
                    let value = if node == root && matches!(name, "width" | "height") {
                        dimension(value)?
                    } else if matches!(tag, "linearGradient" | "radialGradient") {
                        scalar(value.strip_suffix('%').unwrap_or(value))?
                    } else { scalar(value)? };
                    if matches!(name, "width" | "height" | "r" | "rx" | "ry" | "stroke-width" | "fr") {
                        ensure!(value >= 0.0, "svg.admission.geometry: dimensions and radii cannot be negative");
                    }
                }
            }
        }
    }
    for (id, kind) in references {
        let tag = ids.get(&id).context("svg.admission.reference: fragment refers to a missing ID")?;
        ensure!(match kind {
            "paint" => matches!(tag.as_str(), "linearGradient" | "radialGradient"),
            "clip" => tag == "clipPath",
            "description" => matches!(tag.as_str(), "title" | "desc"),
            _ => !matches!(tag.as_str(), "title" | "desc" | "stop"),
        }, "svg.admission.reference: fragment has an incompatible target");
    }
    for id in inheritance.keys() { check_reference_chain(id, &inheritance, &mut BTreeSet::new(), 0)?; }
    inspect_document(&document)?;
    Ok(document)
}

pub fn inspect_document(document: &Document<'_>) -> Result<RootGeometry> {
    let root = document.root_element();
    Ok(RootGeometry {
        view_box: root.attribute("viewBox").map(view_box).transpose()?,
        width: root.attribute("width").map(dimension).transpose()?,
        height: root.attribute("height").map(dimension).transpose()?,
        preserve_aspect_ratio: root.attribute("preserveAspectRatio").map(|value| {
            aspect_ratio(value)?; Ok::<_, anyhow::Error>(value.to_owned())
        }).transpose()?,
    })
}

fn allowed_attribute(tag: &str, name: &str) -> bool {
    if matches!(name, "id" | "role" | "aria-label" | "aria-labelledby" | "aria-describedby" | "lang") { return true; }
    if matches!(tag, "svg" | "g" | "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon" | "use")
        && matches!(name, "fill" | "stroke" | "stroke-width" | "fill-rule" | "clip-rule" | "stroke-linecap" |
            "stroke-linejoin" | "stroke-miterlimit" | "opacity" | "fill-opacity" | "stroke-opacity" | "transform" | "clip-path") { return true; }
    match tag {
        "svg" => matches!(name, "width" | "height" | "viewBox" | "preserveAspectRatio" | "version"),
        "g" | "title" | "desc" | "defs" => false,
        "path" => name == "d",
        "rect" => matches!(name, "x" | "y" | "width" | "height" | "rx" | "ry"),
        "circle" => matches!(name, "cx" | "cy" | "r"),
        "ellipse" => matches!(name, "cx" | "cy" | "rx" | "ry"),
        "line" => matches!(name, "x1" | "x2" | "y1" | "y2"),
        "polyline" | "polygon" => name == "points",
        "use" => matches!(name, "x" | "y" | "width" | "height" | "href"),
        "linearGradient" => matches!(name, "x1" | "x2" | "y1" | "y2" | "href" | "gradientUnits" | "gradientTransform" | "spreadMethod"),
        "radialGradient" => matches!(name, "cx" | "cy" | "r" | "fx" | "fy" | "fr" | "href" | "gradientUnits" | "gradientTransform" | "spreadMethod"),
        "stop" => matches!(name, "offset" | "stop-color" | "stop-opacity"),
        "clipPath" => matches!(name, "clipPathUnits" | "transform"),
        _ => false,
    }
}
fn bounded_values(values: &[f64]) -> Result<()> {
    ensure!(values.iter().all(|value| value.is_finite() && value.abs() <= MAX_NUMBER),
        "svg.admission.number: path/transform coordinates exceed the finite bounded range");
    Ok(())
}
fn bounded_transform(value: svgtypes::TransformListToken) -> Result<()> {
    use svgtypes::TransformListToken;
    match value {
        TransformListToken::Matrix { a, b, c, d, e, f } => bounded_values(&[a,b,c,d,e,f]),
        TransformListToken::Translate { tx, ty } => bounded_values(&[tx,ty]),
        TransformListToken::Scale { sx, sy } => bounded_values(&[sx,sy]),
        TransformListToken::Rotate { angle } | TransformListToken::SkewX { angle } | TransformListToken::SkewY { angle } => bounded_values(&[angle]),
    }
}
fn bounded_segment(value: svgtypes::PathSegment) -> Result<()> {
    use svgtypes::PathSegment;
    match value {
        PathSegment::MoveTo {x,y,..} | PathSegment::LineTo {x,y,..} | PathSegment::SmoothQuadratic {x,y,..} => bounded_values(&[x,y]),
        PathSegment::HorizontalLineTo {x,..} => bounded_values(&[x]),
        PathSegment::VerticalLineTo {y,..} => bounded_values(&[y]),
        PathSegment::CurveTo {x1,y1,x2,y2,x,y,..} => bounded_values(&[x1,y1,x2,y2,x,y]),
        PathSegment::SmoothCurveTo {x2,y2,x,y,..} => bounded_values(&[x2,y2,x,y]),
        PathSegment::Quadratic {x1,y1,x,y,..} => bounded_values(&[x1,y1,x,y]),
        PathSegment::EllipticalArc {rx,ry,x_axis_rotation,x,y,..} => {
            ensure!(rx >= 0.0 && ry >= 0.0, "svg.admission.path: arc radii cannot be negative");
            bounded_values(&[rx,ry,x_axis_rotation,x,y])
        }
        PathSegment::ClosePath {..} => Ok(()),
    }
}
fn color(value: &str) -> bool { value == "none" || value.strip_prefix('#').is_some_and(|value|
    matches!(value.len(), 3 | 6) && value.bytes().all(|c| c.is_ascii_hexdigit())) }
fn valid_id(value: &str) -> bool { !value.is_empty() && value.len() <= 128 && value.bytes().enumerate().all(|(i,c)|
    c.is_ascii_alphabetic() || c == b'_' || (i > 0 && (c.is_ascii_digit() || b".:-".contains(&c)))) }
fn fragment_url(value: &str) -> Result<&str> {
    value.strip_prefix("url(#").and_then(|value| value.strip_suffix(')')).filter(|value| valid_id(value))
        .context("svg.admission.resource: paints and clips require a plain internal fragment URL")
}
fn scalar(value: &str) -> Result<f64> {
    let number: f64 = value.parse().context("svg.admission.number: expected a finite numeric user unit")?;
    ensure!(number.is_finite() && number.abs() <= MAX_NUMBER, "svg.admission.number: number exceeds bounded range");
    Ok(number)
}
fn dimension(value: &str) -> Result<f64> {
    let number = scalar(value.strip_suffix("px").unwrap_or(value))?;
    ensure!((0.000_001..=MAX_NUMBER).contains(&number), "svg.admission.dimension: root dimensions must be positive unitless orpx numbers");
    Ok(number)
}
fn number_list(value: &str, maximum: usize) -> Result<Vec<f64>> {
    let mut values = Vec::new();
    for number in svgtypes::NumberListParser::from(value) {
        let number = number.context("svg.admission.number_list: invalid number list")?;
        ensure!(number.is_finite() && number.abs() <= MAX_NUMBER && values.len() < maximum,
            "svg.admission.number_list: list exceeds numeric or length bounds");
        values.push(number);
    }
    Ok(values)
}
fn view_box(value: &str) -> Result<[f64; 4]> {
    let values = number_list(value, 4)?;
    ensure!(values.len() == 4 && values[2] >= 0.000_001 && values[3] >= 0.000_001,
        "svg.admission.view_box: viewBox requires four finite values and positive extent");
    Ok([values[0], values[1], values[2], values[3]])
}
fn aspect_ratio(value: &str) -> Result<()> {
    let parts = value.split_ascii_whitespace().collect::<Vec<_>>();
    if parts.as_slice() == ["none"] { return Ok(()); }
    ensure!((parts.len() == 1 || parts.len() == 2) && matches!(parts[0],
        "xMinYMin" | "xMidYMin" | "xMaxYMin" | "xMinYMid" | "xMidYMid" | "xMaxYMid" | "xMinYMax" | "xMidYMax" | "xMaxYMax")
        && (parts.len() == 1 || matches!(parts[1], "meet" | "slice")),
        "svg.admission.aspect: unsupported preserveAspectRatio");
    Ok(())
}
fn check_reference_chain(id: &str, graph: &BTreeMap<String, Vec<String>>, visiting: &mut BTreeSet<String>, depth: usize) -> Result<()> {
    ensure!(depth <= 16 && visiting.insert(id.to_owned()), "svg.admission.reference: cyclic or excessively deep href chain");
    for next in graph.get(id).into_iter().flatten() { check_reference_chain(next, graph, visiting, depth + 1)?; }
    visiting.remove(id); Ok(())
}
