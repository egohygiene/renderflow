# SVG viewport preparation — 2026-12-07

Issue: [#532](https://github.com/egohygiene/renderflow/issues/532). Dependency: [#531](https://github.com/egohygiene/renderflow/issues/531).

This checkpoint preserves the independently authored viewport module and seven regression test sources before the shared #531 SVG backend freezes. The files are deliberately not wired into the crate in this preparation branch. They require the agreed shared admission API (`parse_document`, `inspect_document`, optional validated `RootGeometry.view_box`) and subsequent typed operation/CLI/config/SDK/planning/publication integration on the frozen #531 head.

The source preserves every unrelated XML byte and changes only explicitly selected root dimensions/aspect and a caller-supplied missing viewBox. It does not scale path coordinates, infer a coordinate system, copy upstream AGPL script code, mutate source files or claim Optiflow optimization.

Validation is **NOT RUN**: the selected Cloud environment failed to start. No compilation, formatting, tests, visual/provider/platform qualification or capability availability is established. This is a durable preparation checkpoint, not the completed #532 draft PR or issue acceptance. Native collision/source-preservation tests and documentation follow integration.
