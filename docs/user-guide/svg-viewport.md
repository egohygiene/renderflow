# SVG viewport derivatives

This candidate implements Renderflow #532 on the shared SVG build boundary from #531. Compilation, tests, visual checks and native execution have **not run** in this session because the selected build environment failed to start. The source checkpoint does not establish released capability support.

A viewport derivative changes the SVG root's width, height and explicitly selected aspect policy. It preserves path coordinates, transforms, IDs, fragment references, accessibility text, namespace declarations and every unrelated XML byte in the admitted source. It creates a separate SVG artifact.

## Use the same native CLI, configuration and SDK

```sh
renderflow svg viewport --input examples/svg/mark.svg \
  --output-directory ./svg-viewport-trial --preset icon-64 --dry-run
renderflow svg viewport --input examples/svg/mark.svg \
  --output-directory ./svg-viewport-trial --preset icon-64
renderflow build --config examples/svg/viewport.yaml --dry-run
renderflow build --config examples/svg/viewport.yaml
```

The configuration example publishes to its config-relative new bundle `examples/svg/viewport-64-output`. Each successful build retains original `source.svg`, separate `output.svg`, native plan/run sidecars and canonical build receipts. Existing destinations and portable aliases of reserved evidence filenames are refused. The optional `icon-64` and `tile-512` presets select dimensions for this one algorithm; explicit width/height together override them.

For a missing coordinate system, supply four known source values, for example `--source-view-box=-2,-1,40,20`. Select `--unit px` or `--unit user-units` and `--aspect preserve|meet|slice|stretch` explicitly when needed.

The shared SDK exports `renderflow::svg::{ViewportSettings, ViewportDimension, ViewportUnit, ViewportAspect, SvgOperation, SvgRequest, resolve, execute}`. Select `SvgOperation::Viewport { settings }`. Configuration uses `execution.svg.operation.kind: viewport` and one exact required SVG target. Resolve once, inspect the frozen `viewport_effect`, then execute that same object. Later configuration edits do not change the frozen request; source changes still refuse publication.

The native artifact forest retains the explicit operation, provider, effect and source lineage. Its format-only graph view has no SVG self-edge. Equal source/derivative content hashes remain actual equal hashes with separate artifact lineage and destination; no source-identity export or synthetic content hash is substituted. Fidelity stays conservative and review-required.

## Select dimensions and source coordinates

Settings are typed and closed; unknown fields and units are rejected.

```json
{
  "width": {"value": 64, "unit": "px"},
  "height": {"value": 64, "unit": "px"},
  "aspect": "preserve"
}
```

Both dimensions are mandatory, finite and between 0.000001 and 10000000. Supported units are `px` and `user_units` (an explicit unitless root value). Percentages, em/rem, viewport-relative units and physical units such as mm/pt are outside this initial contract.

An existing valid viewBox remains byte-for-byte unchanged, including a nonzero origin, non-square extent and its original numeric formatting. The requested output dimensions never imply source coordinates.

A missing viewBox requires caller-supplied `source_view_box`:

```json
{
  "width": {"value": 512, "unit": "px"},
  "height": {"value": 512, "unit": "px"},
  "source_view_box": [-2, -1, 40, 20],
  "aspect": "meet"
}
```

The four values describe the known source coordinate system: minimum x, minimum y, width and height. Origins must be finite and within ±10000000; extents must also be at least 0.000001. Original root width/height alone do not supply a missing viewBox. A supplied viewBox on a source that already has one acts as an exact assertion; a conflicting assertion fails.

The 64×64 and 512×512 examples use the same transformation. Catalog-specific naming, automatic path scaling and guessed universal coordinate systems are outside this operation.

## Select aspect behavior

| Value | Root behavior | Result for non-square artwork in a square viewport |
| --- | --- | --- |
| `preserve` | Keep the existing attribute, including its absence and SVG's default. | Follow the source's declared/default mapping. |
| `meet` | Set `xMidYMid meet`. | Fit the complete viewBox with unused space when needed. |
| `slice` | Set `xMidYMid slice`. | Fill the viewport and crop overflow. |
| `stretch` | Set `none`. | Scale the axes independently; proportions may change. |

The derivative reports its selected policy and actual changed root attributes. Existing matching values keep their original XML spelling. Repeating the same selection produces identical bytes.

## Source admission and preservation

The shared inert SVG profile accepts bounded outlined geometry, supported transforms, title/description text, accessibility IDs, and supported internal references. It preserves declarations and references exactly while changing only selected unqualified root attributes. Complete parser-provided attribute ranges avoid reserializing artwork or namespaces.

Unsupported source constructs fail with a diagnostic. The initial profile excludes active content, external resources, graphical text/fonts, stylesheets, filters, masks and foreignObject. Source dimensions/geometry must already satisfy admission; requested dimensions do not repair malformed source.

The raw library operation returns derivative bytes. The native build integration owns planning identity, source-digest revalidation, staged output publication, collision policy and provenance. A selected viewport operation can legitimately produce bytes identical to its input; evidence must retain the actual equal hashes and the explicit operation identity.

## Qualification

The prepared regression sources cover byte-exact metadata/IDs/references/path preservation, explicit missing geometry, non-square viewBox preservation, aspect policies, invalid dimensions/units/source geometry, idempotence and numeric-entity spelling. Authored native controls also cover SDK/canonical dry-run and frozen execution, same-format planning, equal-byte lineage, reserved filename collisions, no-clobber publication, source drift and cancellation. These controls remain unexecuted.

Applicable local checks after that integration include:

```sh
cargo fmt --all --check
cargo test --package renderflow --lib image::svg --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

These commands are proposed verification instructions; no result is claimed here. Visual/provider/platform acceptance and publication remain separate from authored source.
