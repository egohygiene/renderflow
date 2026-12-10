use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use super::viewport::{ViewportSettings, VIEWPORT_PROVIDER};
pub const SVG_POLICY_V1: &str = "renderflow.svg-build/v1";
pub const SVG_PLAN_V1: &str = "renderflow.svg-plan/v1";
pub const SVG_TOOL_ID: &str = "tool.renderflow-svg";
pub const SVG_TRANSFORM_ID: &str = "native.svg";
pub const SVG_PROVIDER: &str = "renderflow.svg-raster/v2;resvg=0.48.1;usvg=0.48.1;tiny-skia=0.12.0;png=0.18.1;rgba8;assumed-srgb;no-external-resources;outlined-text;linear-object-bbox-pad;compression=fast;filter=sub";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", try_from = "String")]
pub enum RasterFit { #[default] Contain, Cover, Stretch }
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RasterSettings {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub fit: RasterFit,
    #[serde(default = "default_background")]
    pub background: String,
    #[serde(default = "default_dpi")]
    pub dpi: u32,
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}
fn default_background() -> String { "transparent".to_owned() }
fn default_dpi() -> u32 { 96 }
impl RasterSettings {
    pub fn social_card() -> Self {
        Self { width: 1200, height: 600, fit: RasterFit::Contain,
            background: "transparent".to_owned(), dpi: 96, metadata: BTreeMap::new() }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.width > 0 && self.height > 0 && self.width <= 8192 && self.height <= 8192
            && u64::from(self.width) * u64::from(self.height) <= 16_777_216,
            "svg.raster.dimensions: canvas exceeds8192axis/16Mpixel bounds");
        ensure!((36..=600).contains(&self.dpi), "svg.raster.dpi: DPI must be36..600");
        ensure!(self.background == "transparent" || self.background.strip_prefix('#').is_some_and(|hex|
            hex.len() == 6 && hex.bytes().all(|value| value.is_ascii_hexdigit())),
            "svg.raster.background: use transparent or #RRGGBB");
        ensure!(self.metadata.len() <= 4 && self.metadata.iter().all(|(key, value)|
            matches!(key.as_str(), "Title" | "Description" | "Author" | "Copyright")
            && !value.is_empty() && value.len() <= 4096
            && !value.chars().any(char::is_control)),
            "svg.raster.metadata: only bounded caller-supplied Title/Description/Author/Copyright are supported");
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SvgOperation {
    Raster { settings: RasterSettings },
    Viewport { settings: ViewportSettings },
}
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SvgBuildPolicy {
    pub schema: String,
    pub operation: SvgOperation,
}
impl SvgBuildPolicy {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.schema == SVG_POLICY_V1, "svg.build.schema: unsupported SVG build policy");
        match &self.operation {
            SvgOperation::Raster { settings } => settings.validate(),
            SvgOperation::Viewport { settings } => settings.validate(),
        }
    }
}

impl SvgOperation {
    pub fn output_format(&self) -> &'static str { match self { Self::Raster{..} => "png", Self::Viewport{..} => "svg" } }
    pub fn capability(&self) -> &'static str { match self { Self::Raster{..} => "svg.raster.png", Self::Viewport{..} => "svg.viewport.svg" } }
    pub fn provider_profile(&self) -> &'static str { match self { Self::Raster{..} => SVG_PROVIDER, Self::Viewport{..} => VIEWPORT_PROVIDER } }
    pub fn validator(&self) -> &'static str { match self { Self::Raster{..} => "svg.raster.canonical_png", Self::Viewport{..} => "svg.viewport.inert_derivative" } }
}

impl TryFrom<String> for RasterFit {
    type Error = String;
    fn try_from(value: String) -> std::result::Result<Self, Self::Error> {
        match value.as_str() {
            "contain" => Ok(Self::Contain),
            "cover" => Ok(Self::Cover),
            "stretch" => Ok(Self::Stretch),
            _ => Err("SVG raster fit must be contain, cover or stretch".to_owned()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RasterSettingsWire {
    width: u32,
    height: u32,
    #[serde(default)]
    fit: RasterFit,
    #[serde(default = "default_background")]
    background: String,
    #[serde(default = "default_dpi")]
    dpi: u32,
    #[serde(default)]
    metadata: BTreeMap<String, String>,
}

impl<'de> Deserialize<'de> for RasterSettings {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where D: serde::Deserializer<'de> {
        let value: RasterSettingsWire = super::serde_map::deserialize(deserializer)?;
        Ok(Self { width: value.width, height: value.height, fit: value.fit, background: value.background, dpi: value.dpi, metadata: value.metadata })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SvgBuildPolicyWire {
    schema: String,
    operation: SvgOperation,
}

impl<'de> Deserialize<'de> for SvgBuildPolicy {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where D: serde::Deserializer<'de> {
        let value: SvgBuildPolicyWire = super::serde_map::deserialize(deserializer)?;
        Ok(Self { schema: value.schema, operation: value.operation })
    }
}
