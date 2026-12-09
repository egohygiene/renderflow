---
schema: egohygiene.architecture-decision/v1
id: ADR-0005
title: Project selected native signal evidence without inventing meters
status: proposed
date: '2026-12-09'
decision_scope: repository
owners: [egohygiene/renderflow]
visibility: public
approval: null
issue: https://github.com/egohygiene/renderflow/issues/397
pull_request: https://github.com/egohygiene/renderflow/pull/538
implementation_status: in_progress
evidence:
  - type: implementation
    url: https://github.com/egohygiene/aniflow/commit/fa1f39fb355704687b68ffa2b83480458ddb9213
    description: Pinned public producer source/schema; not an executed or qualified measurement.
related: [ADR-0001, ADR-0003]
supersedes: []
superseded_by: []
affected_repositories: [egohygiene/renderflow]
affected_contracts: []
exceptions: []
---

# ADR-0005: Project selected native signal evidence without inventing meters

## Context

The existing selected v2 Sonic profile projects legacy global loudness
evidence for 48-kHz PCM16. Native-v3 source reports preserve PCM16/24/float32
sample statistics and finite headroom, while explicitly withholding qualified
LUFS/LRA/true-peak measurements. Silently reusing the meter profile would
mislabel the method or reject legitimate positive float peaks.

## Proposed decision

Add one explicit mutually exclusive native context through the existing
Sonic capture/projection/DNA/readback owner. Bind actual retained source/PCM,
clock/precision, upstream reports and provider/tool/method identities. Project
source-reported channel facts and explicit unavailable meters; summarize
bounded sorted regions without another audio engine or fabricated inference.
No sibling source/library dependency, tool execution or approval is added.

Absent and v2 paths keep their prior encoding/semantic identities. Native
selection gets distinct normalizer/description revisions and honest
source-reported/evidence limits. Existing low-level parser/helpers are reused
without widening the v2 validator's numeric or unavailable-value domain.

## Limits and alternatives

Copying an analyzer or recomputing samples would create a second owner.
Treating reported statistics as loudness or ownership would invent authority.
This bounded profile intentionally refuses unsupported channels/formats/tool
versions. It checks mathematical/lineage consistency rather than proving
sample accuracy, native qualification, provider authenticity or musical quality.

All executable checks and real producer/native/media evidence remain pending.
Approval stays null and this decision stays proposed; source merge does not
ratify it. #397 and final Flow #88 retain their broader scope.
