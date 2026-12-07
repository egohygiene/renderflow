# SVG native derivative checkpoint

Issue #531: native SVG→PNG, configurable social-card profile, canonical build/CLI/SDK integration. #532 follows with an explicitly selected same-format viewport operation through the same native SVG backend; no graph self-edge is added.

This first remote checkpoint freezes the shared admission/geometry/settings interface only. The remaining renderer/build/publication/wiring/tests are in progress. No runtime tests ran because the managed environment failed startup. Existing composition admission stays unchanged. New code is independent MIT implementation of the issue requirements; no archived AGPL script code is copied or translated.

Shared parse_document(bytes) returns a borrowed roxmltree document after inert XML/resource admission; inspect_document returns optional validated RootGeometry. Viewport owns byte-range root edits and re-admits output. The raster operation separately constrains unsupported rendering features and bounded allocation.
