# SVG viewport source closeout — December10,2026

Owner [#532](https://github.com/egohygiene/renderflow/issues/532).
The existing merged transform already covers the scoped source implementation;
this checkpoint maps it rather than adding another resizer.

| Required behavior | Existing owner / authored coverage | Current limit |
| --- | --- | --- |
| Typed dimensions/units/aspect | `image/svg/viewport.rs`, `ViewportSettings`; positive finite unitless/px, preserve/meet/slice/stretch | No physical/percent viewport units |
| Existing or explicit source coordinates | Existing viewBox preserved; supplied assertion must match; missing viewBox requires supplied source_view_box | No inferred universal coordinate system |
| Separate derivative and original preservation | Existing SVG build/native publication owner | Native no-clobber/source-preservation controls NOT RUN |
| Root metadata/namespace/accessibility/reference effects | Complete root-attribute span patches, re-admission of returned XML, effect report | Only admitted inert XML; artwork coordinates and unrelated source bytes remain unchanged |
| Shared CLI/SDK/config and identity | Existing`SvgOperation::Viewport`, captured build planning, provider/settings/source bindings | No parallel renderer or optimizer |
| Generated fixtures | `viewport_tests.rs` and`viewport_integration_tests.rs` | Authored, NOT RUN |
| Documentation and qualification | Existing viewport guide and deferred command below | Visual/platform/native/release evidence remains pending |

The gradient extension in draft#541 changes only raster paint admission.
Viewport rewriting already preserves admitted gradient definitions without
rasterizing or changing their coordinates. SVG size optimization remains
Optiflow-owned; viewport presentation changes are not a lossless byte-savings
claim.

```sh
cargo test --locked --package renderflow --lib image::svg
```

This command is queued for the later authorized sweep. All builds/compiler/
tests/fmt/lint/schema engines/native/Mac/visual/CI/release remain **NOT RUN** here.
No acceptance box is promoted from authored coverage alone.

See [viewport behavior](../../user-guide/svg-viewport.md),
[SVG source profile](../../svg.md), and existing
[tests](../../../crates/renderflow-core/src/image/svg/viewport_tests.rs).
