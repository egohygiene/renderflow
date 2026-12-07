//! Native SVG derivatives. Source admission, operations and publication are separate.
pub mod admission;
pub mod build;
mod model;
mod serde_map;
pub mod raster;
pub mod viewport;
pub use viewport::{ViewportAspect, ViewportDimension, ViewportEffect, ViewportSettings, ViewportUnit};
pub use model::{RasterFit, RasterSettings, SvgBuildPolicy, SvgOperation, SVG_PLAN_V1, SVG_POLICY_V1, SVG_PROVIDER, SVG_TOOL_ID, SVG_TRANSFORM_ID};

pub use build::{SvgRequest, SvgLimits, SvgPlan, ResolvedSvg, resolve, execute};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod shape_tests;

#[cfg(test)]
mod viewport_integration_tests;
