# SVG raster candidate — #531

The native source/operation API is implemented in this draft. It shares CLI/SDK/config state and fresh no-replace artifact publication; #532 can extend the same native backend with a separate SVG viewport operation. No SVG graph self-edge or composition-profile expansion is introduced.

Execution environment startup failed. Rust compilation, formatting, Clippy, tests, actual image rendering, native OS trials and all hosted CI are **NOT RUN**. Static peer/API inspection and documentation projection are separate evidence only. Runtime/visual/platform qualification remains false. No issue/release gate is closed by this candidate.

## Shared extension seam

- image/svg/admission.rs: parse_document(bytes) -> borrowed roxmltree Document after bounded inert admission; inspect_document(&Document) -> RootGeometry. Optional geometry is preserved for viewport; raster imposes its separate representability/subset profile.
- model.rs: SvgBuildPolicy and internally tagged SvgOperation. operation methods output_format, capability, provider_profile, validator localize native settings/evidence. RasterSettings is the single canvas/fit/background/DPI/metadata model.
- image/svg/build.rs: SvgRequest + SvgLimits -> ResolvedSvg; resolve captures selected bytes/digest/inode; execute reobserves source and publishes new source/derivative artifacts with normal RunManifest/forest joins. Fidelity dispatch and plan/production matches are operation-specific. Native receipts are svg-plan.json (compact) and svg-run.json.
- spec/svg.rs: exact native-source/target/control admission. execution.svg is optional and skipped when absent, preserving prior normalized spec serialization. Native settings belong here rather than free-form target options.
- planning/build_svg.rs: canonical facade dispatch; no reloading after resolution. build-plan.json is compact, renderflow-run.json binds effective normalized spec and exact build-plan bytes while retaining native sidecars.
- cli SvgCommands -> commands/svg.rs -> same public native SDK. image/svg/mod.rs and lib.rs expose renderflow::svg.

532 must introduce operation-specific Svg output/provider/fidelity, permit explicit same-format native publication without a graph self-edge, and preserve source_identity=false even if actual input/output SHA-256 values match. Keep its parser on shared admission and edit only root attribute byte ranges.

## Authored controls and limits

Fourteen focused generated-fixture Rust controls cover actual PNG decode/fit/alpha, nonzero origins/px dimensions, DPI/metadata/determinism, unsafe input/refusal, f32 precision hazards, native publication/source preservation/no-clobber, drift/cancellation/budgets, canonical dry-run/frozen config, CLI/policy admission, structural placement/reference cycles, object/string schema parity, numeric paint rules and local/nested transform precision. They remain unexecuted.

The source is bounded to 4 MiB / 16384 XML nodes / 16 levels / 65536 declared path segments or coordinate pairs. The PNG canvas is bounded to 8192 per axis / 16777216 pixels; encoded/decoded output is bounded to 64 MiB. Existing conservative composition raster-tree allocation accounting is reused with the actual outer transform (384 MiB surface envelope), without changing composition source admission. This is an authored resource profile, not OS memory/CPU isolation.

The initial raster profile refuses CSS, fonts/text, images/external resources, scripts, masks, filters, use, clipping and gradients. The common read-only viewport vocabulary remains broader. Rasterization is lossy; source retention and lossless PNG coding do not preserve vector editability or establish visual equivalence. Conservative f32 precision controls can refuse extreme/fractional geometry rather than accept a silent provider fallback.

## Review and follow-up

See docs/svg.md, generated examples, proposed ADR-0004 and docs/user-guide/conversion-map.md supplement. No AGPL script was copied or translated. Dependencies are existing locked renderer/XML/PNG dependencies. The ADR remains proposed, awaiting normal human decision lifecycle.

Run formatting/build and focused tests when a runtime is available; then inspect actual pixels and native portability before qualifying or releasing. A failure after directory reservation can retain a new partial bundle; no completion receipt or automatic overwrite/recovery is inferred.

Parent corrections also refuse object-form unit enums and positional request sequences, validate miter/focal-radius rules before a provider can normalize them, and compare local plus recursively composed f64 transform intent against the actual pinned f32 concatenation using a source-extent translation tolerance. These are authored/static controls; Rust and native execution remain NOT RUN.

The final raster-only numeric domain additionally budgets four f32 epsilons times maximum absolute coordinate magnitude against 1e-5 of the relevant source-axis extent. It observes viewBox/bbox edges, normalized path/line points and local/cumulative translations. This explicitly refuses the large-origin/small-extent arithmetic-cancellation class; source-coordinate viewport rewriting does not use this f32 raster budget. The bounded declared subset is now frozen pending actual qualification.
