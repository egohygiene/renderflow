---
schema: aether.architecture-document/v1
id: renderflow-decisions
title: Renderflow Decisions
kind: architecture-document
version: 0.1.2
status: draft
owners:
  - egohygiene
created: 2026-08-19
updated: 2026-12-14
governed_by:
  - architecture-decisions
depends_on:
  - renderflow-principles
  - renderflow-epistemology
  - renderflow-foundations
  - renderflow-system
  - renderflow-architecture
related:
  - renderflow-purpose
  - renderflow-vision
  - renderflow-pillars
  - renderflow-manifesto
supersedes: []
---

# Renderflow Decisions

## Docling decision-packet continuation

The existing proposed [Docling evaluation ADR0006](docs/decisions/ADR-0006-docling-evaluation.md)
now has a [structured final-review packet](docs/work/530/REVIEW-20261214.md).
It records current source/reference inventory and explicit unknown native,
semantic/license/resource measurements. Adopt/adapt/defer/reject remains a real
final-B4 reviewer decision; no source packet ratifies it or changes defaults.


## Proposed summary consumer continuation

[ADR-0005](docs/decisions/ADR-0005-summary-consumer.md) records the proposed
native summary readback/consumer boundary. It reuses the existing runtime,
source capture, artifact observer and explicit review owner; it does not ratify
an interoperable suite runtime or promote source contracts into releases.


## Purpose

This document preserves significant accepted architectural choices and their rationale. Issues coordinate work, proposals explore alternatives, and this file records decisions that constrain future implementation.

## Governance

Do not rewrite historical context to fit current understanding. Amend a record for corrections that do not change meaning; supersede it with a new record when the decision changes materially.

## Index

- ADR-0001: Use a directed acyclic graph as the canonical execution model
- ADR-0002: Keep YAML specifications declarative and versionable
- ADR-0003: Expose both a standalone CLI and reusable Rust library
- [ADR-0004: Keep SVG derivatives on one frozen native source boundary](docs/decisions/ADR-0004-native-svg.md) — proposed, 2026-12-07

## ADR-0001: Use a directed acyclic graph as the canonical execution model

- **Status:** Accepted as the current architectural direction
- **Date:** 2026-08-19
- **Context:** Repository evidence and ecosystem ownership require an explicit durable boundary.
- **Decision:** Use a directed acyclic graph as the canonical execution model.
- **Consequences:** The choice improves ownership and predictability while requiring maintained contracts, validation, and migration discipline.
- **Reconsider when:** New evidence shows that the boundary prevents standalone usefulness, safety, portability, or maintainability.

## ADR-0002: Keep YAML specifications declarative and versionable

- **Status:** Accepted as the current architectural direction
- **Date:** 2026-08-19
- **Context:** Repository evidence and ecosystem ownership require an explicit durable boundary.
- **Decision:** Keep YAML specifications declarative and versionable.
- **Consequences:** The choice improves ownership and predictability while requiring maintained contracts, validation, and migration discipline.
- **Reconsider when:** New evidence shows that the boundary prevents standalone usefulness, safety, portability, or maintainability.

## ADR-0003: Expose both a standalone CLI and reusable Rust library

- **Status:** Accepted as the current architectural direction
- **Date:** 2026-08-19
- **Context:** Repository evidence and ecosystem ownership require an explicit durable boundary.
- **Decision:** Expose both a standalone CLI and reusable Rust library.
- **Consequences:** The choice improves ownership and predictability while requiring maintained contracts, validation, and migration discipline.
- **Reconsider when:** New evidence shows that the boundary prevents standalone usefulness, safety, portability, or maintainability.

## Open decisions

- Release and compatibility policy for the first stable version.
- Exact self-hosted, managed, and organization-integrated deployment boundaries.
- Which target systems must exist before the architecture status may become active.

## Evidence and uncertainty

- **Observed:** The repository README and checked-in implementation establish a specification-driven Rust rendering engine that plans and executes reusable transformation graphs for publication-ready artifacts.
- **Decided for this draft:** The repository owns the bounded concern described here and participates through versioned contracts.
- **Proposed:** Target systems and later roadmap phases remain proposals until accepted and implemented.
- **Open question:** Which parts of this draft should become active in the first independently versioned release?

## Identifier format migration (2026-10-18)

The maintainer selected four-digit numbering in [Hygiene #73](https://github.com/egohygiene/hygiene/issues/73). This padding-only migration changes current labels and anchors; logical numbers, decision content, dates and disposition remain unchanged. Git retains prior versions. New canonical records use `ADR-NNNN` under Hygiene policy v1.2.0.

| Previous ID | Current ID | Record |
| --- | --- | --- |
| `ADR-001` | `ADR-0001` | [DECISIONS.md](DECISIONS.md#adr-0001-use-a-directed-acyclic-graph-as-the-canonical-execution-model) |
| `ADR-002` | `ADR-0002` | [DECISIONS.md](DECISIONS.md#adr-0002-keep-yaml-specifications-declarative-and-versionable) |
| `ADR-003` | `ADR-0003` | [DECISIONS.md](DECISIONS.md#adr-0003-expose-both-a-standalone-cli-and-reusable-rust-library) |
