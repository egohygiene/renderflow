// Copyright 2026 Ego Hygiene
// SPDX-License-Identifier: MIT

//! A separate SVG root-viewport derivative; artwork coordinates remain source-owned.
//!
//! The shared SVG admission boundary inspects the original and returned document.
//! This module edits only complete unqualified root-attribute spans.

use std::ops::Range;

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};

pub const VIEWPORT_PROVIDER: &str = "renderflow.svg-viewport/v1;roxmltree=0.20.0;utf8;root-attribute-ranges;unitless-px;explicit-viewbox;preserved-path-coordinates;no-external-resources";

const MIN_DIMENSION: f64 = 0.000_001;
const MAX_COORDINATE: f64 = 10_000_000.0;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", try_from = "String")]
pub enum ViewportUnit {
    UserUnits,
    Px,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ViewportDimension {
    pub value: f64,
    pub unit: ViewportUnit,
}

impl ViewportDimension {
    fn attribute(self) -> Result<String> {
        ensure!(
            self.value.is_finite()
                && (MIN_DIMENSION..=MAX_COORDINATE).contains(&self.value),
            "svg.viewport.dimension: width and height must be finite and between 0.000001 and 10000000"
        );
        let suffix = match self.unit {
            ViewportUnit::UserUnits => "",
            ViewportUnit::Px => "px",
        };
        Ok(format!("{}{suffix}", self.value))
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", try_from = "String")]
pub enum ViewportAspect {
    #[default]
    Preserve,
    Meet,
    Slice,
    Stretch,
}

impl ViewportAspect {
    fn attribute(self) -> Option<&'static str> {
        match self {
            Self::Preserve => None,
            Self::Meet => Some("xMidYMid meet"),
            Self::Slice => Some("xMidYMid slice"),
            Self::Stretch => Some("none"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ViewportSettings {
    pub width: ViewportDimension,
    pub height: ViewportDimension,
    /// Explicit source coordinates when absent, or an assertion when present.
    #[serde(default)]
    pub source_view_box: Option<[f64; 4]>,
    #[serde(default)]
    pub aspect: ViewportAspect,
}

impl ViewportSettings {
    pub fn validate(&self) -> Result<()> {
        self.width.attribute()?;
        self.height.attribute()?;
        if let Some(view_box) = self.source_view_box {
            validate_view_box(view_box)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ViewportEffect {
    pub original_width: Option<String>,
    pub original_height: Option<String>,
    pub original_preserve_aspect_ratio: Option<String>,
    pub width: String,
    pub height: String,
    pub view_box: [f64; 4],
    pub view_box_supplied: bool,
    pub aspect: ViewportAspect,
    pub changed_root_attributes: Vec<String>,
    pub artwork_coordinates_changed: bool,
    pub unrelated_xml_bytes_preserved: bool,
}

pub(crate) struct ViewportRewrite {
    pub bytes: Vec<u8>,
    pub effect: ViewportEffect,
}

/// Produce a separate SVG derivative through the shared admission boundary.
pub fn rewrite(bytes: &[u8], request: &ViewportSettings) -> Result<Vec<u8>> {
    Ok(prepare(bytes, request)?.bytes)
}

pub(crate) fn prepare(bytes: &[u8], request: &ViewportSettings) -> Result<ViewportRewrite> {
    request.validate()?;
    let document = super::admission::parse_document(bytes)?;
    let geometry = super::admission::inspect_document(&document)?;
    let prepared = rewrite_admitted(bytes, &document, geometry.view_box, request)?;
    let derivative = super::admission::parse_document(&prepared.bytes)?;
    super::admission::inspect_document(&derivative)?;
    Ok(prepared)
}

fn rewrite_admitted(
    bytes: &[u8],
    document: &roxmltree::Document<'_>,
    view_box: Option<[f64; 4]>,
    request: &ViewportSettings,
) -> Result<ViewportRewrite> {
    let width = request.width.attribute()?;
    let height = request.height.attribute()?;
    if let Some(supplied) = request.source_view_box {
        validate_view_box(supplied)?;
    }
    let (view_box, supplied) = match (view_box, request.source_view_box) {
        (Some(existing), Some(assertion)) => {
            ensure!(
                existing == assertion,
                "svg.viewport.coordinate_system: caller viewBox disagrees with source; viewport transformation never replaces source coordinates"
            );
            (existing, false)
        }
        (Some(existing), None) => (existing, false),
        (None, Some(supplied)) => (supplied, true),
        (None, None) => bail!(
            "svg.viewport.coordinate_system: source has no viewBox; supply explicit source_view_box instead of inferring coordinates"
        ),
    };
    validate_view_box(view_box)?;
    let text = std::str::from_utf8(bytes).context("svg.viewport.utf8: source must be UTF-8")?;
    ensure!(
        document.input_text() == text,
        "svg.viewport.source: admitted document does not match captured source bytes"
    );
    let root = document.root_element();
    let original_width = root.attribute("width").map(str::to_owned);
    let original_height = root.attribute("height").map(str::to_owned);
    let original_preserve_aspect_ratio =
        root.attribute("preserveAspectRatio").map(str::to_owned);
    let mut patches = Vec::new();
    let mut additions = Vec::new();
    let mut changed = Vec::new();
    patch_attribute(root, "width", &width, &mut patches, &mut additions, &mut changed);
    patch_attribute(root, "height", &height, &mut patches, &mut additions, &mut changed);
    if supplied {
        let value = view_box.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        patch_attribute(root, "viewBox", &value, &mut patches, &mut additions, &mut changed);
    }
    if let Some(aspect) = request.aspect.attribute() {
        patch_attribute(
            root, "preserveAspectRatio", aspect, &mut patches, &mut additions, &mut changed,
        );
    }
    if !additions.is_empty() {
        let insertion = opening_tag_insertion(text, root.range().start)?;
        patches.push((insertion..insertion, format!(" {}", additions.join(" "))));
    }
    patches.sort_by_key(|(range, _)| range.start);
    let mut output = Vec::with_capacity(bytes.len() + additions.len() * 32);
    let mut cursor = 0;
    for (range, replacement) in patches {
        ensure!(
            range.start >= cursor && range.end >= range.start && range.end <= bytes.len(),
            "svg.viewport.attribute_range: source ranges overlap or exceed captured bytes"
        );
        output.extend_from_slice(&bytes[cursor..range.start]);
        output.extend_from_slice(replacement.as_bytes());
        cursor = range.end;
    }
    output.extend_from_slice(&bytes[cursor..]);
    Ok(ViewportRewrite {
        bytes: output,
        effect: ViewportEffect {
            original_width,
            original_height,
            original_preserve_aspect_ratio,
            width,
            height,
            view_box,
            view_box_supplied: supplied,
            aspect: request.aspect,
            changed_root_attributes: changed,
            artwork_coordinates_changed: false,
            unrelated_xml_bytes_preserved: true,
        },
    })
}

fn validate_view_box(values: [f64; 4]) -> Result<()> {
    ensure!(
        values.iter().all(|value| value.is_finite() && value.abs() <= MAX_COORDINATE)
            && values[2] >= MIN_DIMENSION
            && values[3] >= MIN_DIMENSION,
        "svg.viewport.view_box: viewBox needs four bounded finite values and positive dimensions"
    );
    Ok(())
}

fn patch_attribute(
    root: roxmltree::Node<'_, '_>,
    name: &str,
    value: &str,
    patches: &mut Vec<(Range<usize>, String)>,
    additions: &mut Vec<String>,
    changed: &mut Vec<String>,
) {
    if root.attribute(name) == Some(value) {
        return;
    }
    // Values come only from finite number formatting or fixed aspect enums.
    let replacement = format!("{name}=\"{value}\"");
    if let Some(attribute) = root.attribute_node(name) {
        patches.push((attribute.range(), replacement));
    } else {
        additions.push(replacement);
    }
    changed.push(name.to_owned());
}

fn opening_tag_insertion(text: &str, start: usize) -> Result<usize> {
    ensure!(
        text.as_bytes().get(start) == Some(&b'<'),
        "svg.viewport.root_range: source root opening tag is unavailable"
    );
    let mut quote = None;
    for (offset, byte) in text.as_bytes()[start..].iter().copied().enumerate() {
        if let Some(active) = quote {
            if byte == active {
                quote = None;
            }
        } else if matches!(byte, b'\'' | b'"') {
            quote = Some(byte);
        } else if byte == b'>' {
            let end = start + offset;
            return Ok(if text.as_bytes().get(end.wrapping_sub(1)) == Some(&b'/') {
                end - 1
            } else {
                end
            });
        }
    }
    bail!("svg.viewport.root_range: source root opening tag is incomplete")
}

#[cfg(test)]
#[path = "viewport_tests.rs"]
mod tests;

impl TryFrom<String> for ViewportUnit {
    type Error = String;
    fn try_from(value: String) -> std::result::Result<Self, Self::Error> {
        match value.as_str() {
            "user_units" => Ok(Self::UserUnits),
            "px" => Ok(Self::Px),
            _ => Err("Unsupported SVG viewport unit".to_owned()),
        }
    }
}

impl TryFrom<String> for ViewportAspect {
    type Error = String;
    fn try_from(value: String) -> std::result::Result<Self, Self::Error> {
        match value.as_str() {
            "preserve" => Ok(Self::Preserve),
            "meet" => Ok(Self::Meet),
            "slice" => Ok(Self::Slice),
            "stretch" => Ok(Self::Stretch),
            _ => Err("Unsupported SVG viewport aspect policy".to_owned()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewportDimensionWire {
    value: f64,
    unit: ViewportUnit,
}

impl<'de> Deserialize<'de> for ViewportDimension {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where D: serde::Deserializer<'de> {
        let value: ViewportDimensionWire = super::serde_map::deserialize(deserializer)?;
        Ok(Self { value: value.value, unit: value.unit })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewportSettingsWire {
    width: ViewportDimension,
    height: ViewportDimension,
    /// Explicit source coordinates when absent, or an assertion when present.
    #[serde(default)]
    source_view_box: Option<[f64; 4]>,
    #[serde(default)]
    aspect: ViewportAspect,
}

impl<'de> Deserialize<'de> for ViewportSettings {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where D: serde::Deserializer<'de> {
        let value: ViewportSettingsWire = super::serde_map::deserialize(deserializer)?;
        Ok(Self { width: value.width, height: value.height, source_view_box: value.source_view_box, aspect: value.aspect })
    }
}
