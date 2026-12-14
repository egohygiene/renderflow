# ADR-0005: Keep summary consumers on the native candidate contract

Status: **Proposed**. Date: 2026-12-14. Owner: Renderflow.
Relates to Flow171 A7/A8 and Flow3.

Renderflow already owns bounded source capture, model catalog/skill resolution,
maintained local/remote clients, candidate validation and exact operator review.
Flow needs a current, independently inspectable result over the public CLI.

Add a read-only summary status surface and advertise publication-summary-local-v1
separately from canonical-build-v1. Status pins the receipt and exact declared
bundle/CAS candidate bytes, then checks existing candidate/native joins.
It never creates a store, invokes inference, approves content or repairs a run.
A caller's exact private deployment profile retains the native budget contract.
A consumer must refuse unsupported guarantees rather than silently dropping
portable context/memory/disk/cost or modality requirements.

The bounded runner, generic graph, model resolver and review authority remain
with their existing owners. Failure/pending/review states stay explicit.
No hidden retries, provider substitution, service installation, model download
or paid fallback is added. Source/contract integration can precede the actual
immutable release; all real-provider/host/semantic qualification remains open.
This proposal has not been ratified by source publication.
