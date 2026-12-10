---
schema: egohygiene.architecture-decision/v1
id: ADR-0006
title: Evaluate Docling on a pinned synthetic boundary before provider adoption
status: proposed
date: '2026-12-09'
decision_scope: repository
owners: [egohygiene/renderflow]
visibility: public
approval: null
issue: https://github.com/egohygiene/renderflow/issues/530
pull_request: https://github.com/egohygiene/renderflow/pull/539
implementation_status: in_progress
evidence:
  - type: upstream_source
    url: https://github.com/docling-project/docling/tree/260458bef5e3c2ac86f5f960e220d7a27b8baea5
    description: Official v2.157.0 CLI, packaging, license and representative output reviewed; no native execution.
related: [ADR-0001, ADR-0003]
supersedes: []
superseded_by: []
affected_repositories: [egohygiene/renderflow]
affected_contracts: [renderflow.docling-evaluation-request/v1, renderflow.docling-evaluation/v1]
exceptions: []
---

# ADR-0006: Evaluate Docling before provider adoption

## Context

Issue #530 asks whether Docling can add an optional document capability.
A package version alone does not pin its Python environment or model weights.
Unmeasured semantic extraction must not silently replace the existing path.

## Proposed decision

Defer production adoption. Add one opt-in, pinned synthetic-PDF evaluation through
existing ProcessExecutor, IntakeEngine, ArtifactStore and publication I/O.
An explicit closed request supplies a pre-provisioned entrypoint/lock and bounded
model inventory. Only verified listed model bytes reach the private work tree.
No installer, implicit provider discovery, default routing or Flow dependency
is introduced.

Retain the original PDF, native structural baseline, bounded upstream JSON,
source/region provenance and actual process observations. Mark peak RSS
unavailable and all runtime/offline/release qualification false. Distinguish the
required provider version from an exact version actually observed by the probe.
Expected-content presence is not a semantic-fidelity score.

## Boundaries and consequences

The declared no-network process policy and offline environment variables do not
enforce an OS sandbox. Transitive binaries, model licenses, hostile local
mutation, real resource measurements and conversion loss remain later review.
Native intake is a structural baseline, not equivalent semantic conversion.
A failed or refused projection cannot become a successful conversion.

Typed Artifact results can later feed an ordinary registered adapter. Flow's
existing adapter still requires normal run/artifact-manifest/publication-
verification contracts; the evaluation packet is never substituted for them.
Only a reviewed adopt/adapt decision can activate that route.

## Validation and disposition

All 11 authored controls are NOT RUN under the current deferred-execution
instruction. No build, formatter, schema engine, Docling/model/provider or CI
was executed. See [the evaluation guide](../user-guide/docling-evaluation.md)
and [checkpoint notes](../work/530/DOCLING-EVALUATION-20261209.md).
This proposal records no ratification, historical migration, full acceptance
of #530/#362/Flow #88, or release readiness.
