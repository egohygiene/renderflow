# Native SVG images

The #531 source candidate prepares bounded SVG-to-PNG rendering, including an explicit 1200×600 social-card preset. The selected Cloud environment failed startup: compilation, formatting, tests, visual checks and native execution are **NOT RUN**. These files describe authored source and proposed trial commands; released capability support remains unqualified.

| Source | Selected operation | Artifact | Current evidence |
| --- | --- | --- | --- |
| Admitted SVG | Native raster with explicit canvas, fit, background, DPI and metadata | Canonical RGBA8 PNG | Authored, unqualified |
| Admitted SVG | Explicit root viewport derivative | Separate SVG | Follow-on #532; its own settings and evidence |
| SVG original | Retention in a new output bundle | Exact original bytes | Revalidated source digest; authored controls |

The generated conversion maps remain snapshots of their selected registry source. This guide records the native SVG policy without claiming regenerated matrix results or a reverse raster-to-vector conversion.

## Try the selected source candidate

The generated [example SVG](../examples/svg/mark.svg) and [build configuration](../examples/svg/social-card.yaml) contain independently authored MIT geometry.

```sh
renderflow build --config examples/svg/social-card.yaml --dry-run
renderflow build --config examples/svg/social-card.yaml
```

The output root is relative to the configuration: `examples/svg/social-card-output`. It must be new. A successful native build retains `source.svg`, `output.png`, `svg-plan.json`, `svg-run.json`, `build-plan.json` and the canonical `renderflow-run.json`. Inspect the receipts separately from the pixels. Reusing an existing destination fails; source files and existing bundles are preserved.

The direct CLI uses the same typed operation:

```sh
renderflow svg raster --input examples/svg/mark.svg \
  --output-directory ./svg-social-card-trial --preset social-card
```

Select explicit `--width` and `--height` together for another canvas. Supported fit values are `contain`, `cover` and `stretch`. Optional `--background` is `transparent` or `#RRGGBB`; `--dpi` selects the PNG resolution metadata. Caller metadata uses repeated `--metadata KEY=VALUE` for Title, Description, Author or Copyright. A preset and explicit dimension overrides must follow the CLI's declared validation, rather than silently ignoring one selection.

The SDK exposes `renderflow::svg::{resolve, execute, SvgRequest, SvgOperation, RasterSettings, SvgLimits}`. Resolve once and execute that frozen request; the build façade and CLI retain this same source/settings identity. Execution rechecks source identity and digest, honors cancellation and byte/storage bounds, and publishes into a fresh bundle with no replacement.

## Geometry and image behavior

Root width/height are supported as positive unitless values or px. A source with both dimensions omitted needs a positive valid viewBox. A single root dimension, missing/zero/ambiguous geometry or unsupported unit produces a diagnostic. Requested canvas dimensions do not invent source coordinates.

Contain preserves aspect and centers the complete viewport; transparent or selected background fills unused space. Cover fills the canvas and crops overflow. Stretch scales the two axes independently. Nonzero viewBox origins remain governed by SVG source coordinates. The PNG canvas is explicit and does not claim path-coordinate scaling or vector preservation.

The initial canvas is bounded to 8192 per axis and 16777216 total pixels. DPI is 36–600 and changes the PNG pHYs metadata; the explicit pixel canvas still controls image dimensions. Metadata is caller-supplied and allowlisted. Each value must contain 1–4096 UTF-8 bytes and no C0 or C1 control characters (U+0000–U+001F or U+007F–U+009F), including a trailing newline. Unicode text is supported; the byte limit is enforced at runtime, while JSON Schema's `maxLength` is a permissive codepoint upper bound. The pinned encoder declares RGBA8, assumed sRGB, compression/filter settings and a canonical complete PNG readback. The renderer uses a conservative f32 approximation profile: collapsed or materially rounded bounds, distinct points that quantize to one point, and unsupported local/cumulative transforms refuse. For each source-coordinate axis, the profile requires 4 × f32 epsilon × maximum absolute coordinate magnitude (including bounding edges and transform translations) to stay at or below 0.00001 × that axis's source viewBox extent, or its intrinsic extent when no viewBox exists. This conservative domain refuses large absolute origins with small viewports before implicit renderer mapping can lose position bits. Centered tiny geometry and asymmetric viewports remain admissible. This raster-only budget does not constrain the separate byte-preserving viewport rewrite. These controls do not prove arbitrary curve topology or visual equivalence.

## Supported source profile

Shared admission accepts bounded outlined geometry, supported transforms, title/description accessibility text and supported internal fragment references. It refuses DTD/entities, processing instructions, scripts, stylesheets, foreignObject, external images/resources, graphical text/fonts, masks and filters.

The original raster v1 profile refused use/clipPath/gradient constructs. Raster v2 below adds a finite independent linear-gradient subset; use/clipPath and other unsupported paints retain explicit refusals. The viewport follow-on can preserve a wider admitted inert vocabulary without raster expansion. Numeric, complexity and renderer-precision guards refuse source that the provider might silently drop or replace.

Rasterization changes the representation and can discard editable vector structure and SVG metadata. Receipts declare lossy output and review requirements. Transparent pixels, canonical syntax validation and successful source hashing do not establish visual quality, accessibility, creative approval or native release support.

## Qualification

Authored controls decode actual generated PNG pixels for dimensions, fit, alpha/background, nonzero origin, repeated bytes, DPI and caller metadata. They also exercise resource/geometry refusal, changed source, cancellation, output bounds, new-destination publication, no-clobber behavior and source/receipt provenance.

```sh
cargo fmt --all --check
cargo test --package renderflow --lib image::svg --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

These checks remain unexecuted here. Native/visual/platform evidence is required before advertising qualified support. The independent implementation uses existing locked MIT/compatible dependencies; it does not copy or translate the archived AGPL scripts.

Native svg-run.json binds the compact svg-plan.json bytes as execution_plan_digest; its standalone source_spec_digest has that same frozen-plan meaning. The canonical build receipt separately binds compact build-plan.json and the effective normalized renderflow/v2 specification. A failure after directory reservation may retain the new partial bundle without a completion receipt. The tool never reuses or automatically deletes it. Local path observations detect observed changes; they do not provide a filesystem sandbox against a hostile concurrent writer.

## Bounded linear-gradient raster profile v2

The SVG raster provider now admits independent `linearGradient` definitions
with objectBoundingBox coordinates0..1 (or0..100%), pad spreading, and2..256
explicit stops. Existing hex stop colors and opacity apply. Default endpoints
remain(0,0)→(1,0); zero/collapsed endpoints, gradient inheritance, transforms,
userSpaceOnUse, radial gradients and other unsupported paints refuse explicitly.

The existing Resvg adapter and conservative parsed-tree allocation checks render
these paints. Composition retains its separate solid-paint profile. Provider
identity changes to`renderflow.svg-raster/v2` and records the bounded paint
policy, so cached source profiles cannot silently substitute the implementation.

Three additional native-color, unsupported-input and profile-isolation controls
are authored, **NOT RUN**. This extends source support; real renderer/host/visual
qualification remains part of the final sweep. The original SVG viewport
rewriter remains independent and preserves admitted gradient XML bytes.
