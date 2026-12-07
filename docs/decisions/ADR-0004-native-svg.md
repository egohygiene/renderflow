---
schema: egohygiene.architecture-decision/v1
id: ADR-0004
title: Keep SVG derivatives on one frozen native source boundary
status: proposed
date: '2026-12-07'
decision_scope: repository
owners: [egohygiene/renderflow]
visibility: public
approval: null
issue: https://github.com/egohygiene/renderflow/issues/531
pull_request: null
implementation_status: in_progress
evidence:
  - type: issue
    url: https://github.com/egohygiene/renderflow/issues/531
    description: Explicit SVG raster and social-card requirements, ownership and independent licensing boundary.
  - type: issue
    url: https://github.com/egohygiene/renderflow/issues/532
    description: Explicit separate SVG viewport derivative and shared admission dependency.
  - type: implementation
    url: https://github.com/egohygiene/renderflow/commit/b8d056fb6cbaf60e17bc4531746465d810512c72
    description: Authored unqualified source checkpoint; not executed verification or human acceptance.
related: [ADR-0001, ADR-0002, ADR-0003]
supersedes: []
superseded_by: []
affected_repositories: [egohygiene/renderflow]
affected_contracts: []
exceptions: []
---

# ADR-0004: Keep SVG derivatives on one frozen native source boundary

## Context

Issues #531 and #532 select geometry/raster derivatives owned by Renderflow. The archived scripts are AGPL-3.0-or-later; this MIT repository independently implements the requirements without copying or translating that code. Artwork rights remain separate. Existing composition plates retain their stricter profile. Generic source-format exports currently mean unchanged source, and a format cycle would misrepresent an explicit viewport operation.

The local operation schemas are renderflow.svg-build/v1 and renderflow.svg-plan/v1; this proposal does not register or amend an organization-wide egohygiene.* contract.

The proposed operation needs inspectable source geometry, explicit caller settings, reproducible artifact identity and preserved originals. A successful parser or generated image cannot supply creative approval, visual quality or native qualification. Shared ADR migration remains the separately scheduled #405; this new proposal preserves the existing inline decisions.

## Decision

Propose one shared inert SVG admission/geometry boundary and a frozen native SVG build backend exposed through the existing CLI, SDK, configuration, planning and publication façade. Raster and root-viewport operations remain distinct typed operations. Their provider/configuration identity binds actual selected settings and source bytes.

Capture bounded local source once, revalidate identity/digest before publication, refuse external resources and unsupported constructs, and publish retained source, separate derivative and linked evidence into a new local bundle. Preserve byte-identical input/output hashes when an explicit operation changes no bytes. Canonical planning must retain the actual native operation without inventing a source-identity export or SVG format-graph self-edge.

Use the existing pinned renderer/PNG dependencies for the raster profile. Require explicit geometry and aspect policy. The viewport operation changes selected root attributes while preserving source coordinates and unrelated XML bytes. Keep source, parser/output validation, runtime execution, visual/platform qualification and release availability as separate evidence states.

## Alternatives considered and rejected

- Copying or translating the archived scripts conflicts with the selected independent MIT implementation and preserves their implicit geometry assumptions.
- Mutable in-place edits prevent original preservation and safe review of separate derivatives.
- A generic FFmpeg image route does not own this typed inert-source/geometry/canonical-PNG contract.
- An SVG-to-SVG format-graph cycle confuses same-format rendering intent with the existing unchanged-source route.
- Expanding the old composition plate profile would change an unrelated established admission boundary.

## Consequences and tradeoffs

The shared boundary prevents divergent SVG parsers and makes plans reproducible. The initial source/raster subsets are intentionally narrow; unsupported fonts, external resources and unqualified constructs fail explicitly. Native operation publication requires a fresh output directory and supports a finite selected operation rather than arbitrary recursive conversions.

The added settings/schemas/tests require maintenance. Authored code and tests remain unqualified until actual checks execute. No lifecycle acceptance, released support or approval is inferred from this proposal or a merge.

## Implementation and evidence links

The issue and immutable source links in front matter identify the selected requirements and authored checkpoint. The native guide is [docs/svg.md](../svg.md); generated examples are [examples/svg](../../examples/svg). This proposal cites the existing local ADR identifiers retained in [DECISIONS.md](../../DECISIONS.md) without changing their historical claims.

The selected environment failed startup. Rust compilation/format/lint/tests, actual PNG/visual/provider runs, native platform proof and hosted CI are NOT RUN for this work.

## Replacement or exit strategy

A replacement provider must retain typed geometry, source identity, no external reads, separate publication and truthful fidelity/evidence semantics. Change the versioned operation/provider identity for materially different bytes. Preserve existing plans, receipts and originals for review and rollback. A broader SVG profile requires new bounded admission and qualification evidence.

## Follow-up work

Integrate #532 on the frozen #531 seam, execute the focused source/raster/publication and canonical façade controls, inspect generated images, and qualify selected native platforms before advertising support. Retain #405's separate governance migration and future post-roadmap audit scope.
