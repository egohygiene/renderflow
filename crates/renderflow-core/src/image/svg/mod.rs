//! Native SVG derivatives. Source admission, operations and publication are separate.
pub mod admission;
mod model;
pub mod raster;
pub use model::{RasterFit, RasterSettings, SvgBuildPolicy, SvgOperation, SVG_PLAN_V1, SVG_POLICY_V1, SVG_PROVIDER, SVG_RUN_V1};
