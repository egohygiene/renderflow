# SVG viewport candidate — #532

This child extends the corrected #531 parent at be49e18a1b03097817653395106bdb2b373039b9. Parent raster/tests and source/PNG precision corrections are preserved. The viewport operation consumes the same bounded inert parser and native source/publication service; existing composition admission is unchanged.

The pure operation edits only selected unqualified root attribute byte ranges, preserves every other XML byte and source coordinate, and re-admits the derivative. Existing viewBox is authoritative. Missing viewBox requires caller knowledge; no universal fallback or path scaling is inferred. Dimensions support positive finite unitless or px values, with explicit preserve/meet/slice/stretch behavior. Settings and nested dimensions are object-only; enums are string-only, matching the closed schema surface.

CLI, public SVG SDK and canonical renderflow/v2 builds select the same frozen native operation. Root effects are recorded in the plan and recomputed before execution. Provider identity describes roxmltree/root-attribute work rather than resvg/PNG. Native artifact/step/forest evidence declares actual fidelity, hashes and source lineage. Byte-identical content remains an explicit derivative; its content hash is not invented and source_identity stays false. The format-only plan has no SVG self-edge; native operation details remain in the artifact forest.

Static and dynamic SVG schema definitions include both operations and enforce operation-matching target formats. Named square presets configure one algorithm. Publication uses new no-replace bundles and reserves evidence filename aliases case-insensitively. Original files, namespaces, metadata, IDs and references are retained within the supported inert vocabulary.

## Validation and review

Execution environment startup failed. Compilation, rustfmt, Clippy, Rust tests, schema-engine runs, CLI/SDK/native trials, visual checks and CI are NOT RUN. Authored source does not qualify a platform, published binary or release. Core and frontend received read-only peer/API/schema-data inspection; that is separate from executed validation.

Eight pure regression sources cover source bytes/metadata/IDs/references, viewBox assertions and missing geometry, aspect, units, invalid source geometry, idempotence and object/string shape parity. Five native controls cover publication/provenance/collisions, equal-byte lineage, SDK/canonical/frozen execution, missing geometry/drift/cancellation and CLI/spec/schema consistency. All remain unexecuted. Run the scoped checks in the guide when a runtime is available and inspect actual outputs before qualification.

The independently authored MIT implementation uses existing dependencies and does not copy/translate the archived AGPL scripts. Proposed ADR-0004 remains proposed. No issue or release gate is closed by this candidate.
