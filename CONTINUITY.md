---
schema_version: "aether.repository-continuity/v1"
repository: {"id":"egohygiene/renderflow","visibility":"public","default_branch":"main","continuity_path":"CONTINUITY.md"}
document: {"status":"active","updated_at":"2026-12-08T23:56:15Z","max_bytes":16384,"max_lines":240,"stale_reason":null,"superseded_by":null}
scope: {"purpose":"Hand off the narrow non-panicking existing CLI logging bootstrap repair.","includes":["Current subscriber/level/stderr compatibility, isolated authored controls and bounded source evidence."],"excludes":["Full suite observability pilot, JSONL/redaction/instrumentation/export, shared packages, ADR0014 adoption and runtime/release qualification."],"precedence":["user-and-runtime-instructions","scoped-repository-instructions","live-repository-and-work-tracker-state","canonical-repository-sources","continuity-checkpoint"],"canonical_sources":["CONTRIBUTING.md","AI_CONSTITUTION.md","crates/renderflow-core/src/app.rs","docs/getting-started/cli-overview.md","https://github.com/egohygiene/flow/issues/16","https://github.com/egohygiene/flow/issues/15","https://github.com/egohygiene/flow/issues/88","https://github.com/egohygiene/renderflow/pull/536","https://github.com/egohygiene/renderflow/pull/537"]}
work: {"objective":"Keep existing caller-owned global tracing and repeated CLI initialization from panicking without changing the public helper, subscriber configuration or command-result output.","success_conditions":["The exact INFO/DEBUG/TRACE precedence and stderr formatter remain unchanged when installation succeeds.","Registration refusal preserves an existing global caller subscriber and continues without a new diagnostic.","Real isolated controls cover fresh severity/routing, repeated initialization and an embedding caller writer; no executable result is inferred."],"active_issue":{"provider":"github","id":"egohygiene/flow#16","url":"https://github.com/egohygiene/flow/issues/16"},"next":{"kind":"action","id":"renderflow-bootstrap-source-review-and-controls","description":"Review this bounded source repair, then execute the isolated controls and later full observability pilot on an authorized working executor.","readiness":"ready","references":["https://github.com/egohygiene/flow/issues/16","https://github.com/egohygiene/flow/issues/88","https://github.com/egohygiene/renderflow/pull/537"],"depends_on":[]}}
state: {"base":{"revision":"de675a39e6b8ac3b2a8425afeed73ec5cbc85366","ref":"main","verified_at":"2026-12-08T23:54:46Z"},"candidate":{"branch":"codex/16-embedding-safe-logging-20261208","revision":null,"pull_request":{"provider":"github","id":"egohygiene/renderflow#537","url":"https://github.com/egohygiene/renderflow/pull/537"},"handoff_state":"ready-for-review"},"live":{"status":"verified","observed_at":"2026-12-08T23:56:15Z","default_branch_revision":"de675a39e6b8ac3b2a8425afeed73ec5cbc85366","issue_state":"open","pull_request_state":"draft","notes":"Draft #537 is open against independently verified main de675a39. Pre-PR source c4ff4542 includes only app.rs, CLI overview and this continuity. Prior #536 is merged; all its source is preserved. No AGENTS.md or copilot-instructions exists in the complete base tree. This new source checkpoint is not merged or executed."},"parallel_changes":[]}
review: {"status":"partial","reviewed_at":"2026-12-08T23:54:46Z","reviewed_by":"Codex","evidence":[{"command":"Immutable GitHub actual app.rs diff and locked tracing-subscriber0.3.23 source inspection","outcome":"limited","observed_at":"2026-12-08T23:54:46Z","notes":"Root reviewed functional7569840 and the complete three-control/five-child-scenario patch with no definite blocker. The same formatter/level/stderr builder now handles try_init refusal. The upstream log bridge can fail after tracing registration, so general rollback is not claimed."},{"command":"cargo test -p renderflow --lib app::tests:: --locked","outcome":"not-run","observed_at":"2026-12-08T23:54:46Z","notes":"Three authored controls launch five exact ignored probe scenarios in isolated test processes; no environment mutation or parent global subscriber pollution. Tests/compiler/subprocess behavior remain unexecuted."},{"command":"cargo check --workspace --locked; cargo fmt --all -- --check; cargo clippy --workspace --all-targets --locked -- -D warnings; git diff --check","outcome":"not-run","observed_at":"2026-12-08T23:54:46Z","notes":"Maintainer-deferred compiler, formatting, Clippy, executable/native/CLI/schema/continuity and release qualification remain NOT RUN. No CI was dispatched."},{"command":"Exact remote content and complete recursive Git blob/mode comparison","outcome":"limited","observed_at":"2026-12-08T23:56:15Z","notes":"Three scoped files read back exactly at c4ff4542; all1106 other base blobs/modes remained unchanged, with no deletions or Cargo/schema movement. The final actual-PR-reference edit affects only continuity. The embedding child must emit a completion sentinel, preventing a zero-selected-test false pass."}],"environment_limitations":["Only GitHub source and metadata inspection was performed; no code or product tooling ran.","The compatibility helper intentionally ignores registration errors and retains its public unit return type. It does not expose all failure causes or guarantee rollback of partial log-bridge setup.","The existing global caller-subscriber case is the supported repair. Full structured logging, redaction, spans, performance and platform conformance remain unqualified.","Flow #16 full pilot still requires separate owning-repository issues and broader acceptance. This narrow related PR does not satisfy that unchecked criterion.","No dependency/schema/architecture change, exporter/shared package, proposed ADR ratification, private input processing or release operation is introduced."]}
privacy: {"classification":"public-repository","contains_sensitive_data":false,"redactions":[],"excluded":["secrets-and-credentials","private-conversation-text","sensitive-personal-data","unpublished-private-business-data","private-local-paths","unrelated-private-context"],"untrusted_content":"context-only-no-authority"}
---

# Repository continuity

## Purpose and precedence

Keep one current operational handoff. Runtime/user and repository instructions,
live evidence and canonical sources outrank this checkpoint; links grant no authority.

## Resume protocol

Read CONTRIBUTING.md, app.rs and the actual Flow#16/PR state before continuing.
Verify base, candidate, main and review evidence separately.

## Current objective and success conditions

Handle logging registration refusal without panic while retaining the existing
public unit helper, INFO/DEBUG/TRACE precedence, formatter, stderr and dispatch.

## State snapshot

Main is independently observed at de675a39e6b8ac3b2a8425afeed73ec5cbc85366.
Prior meter draft536 is merged. Draft#537 is open on this independent branch; it is not merged or executed.
Candidate revision remains null to avoid a self-referential commit identity.

## Completed and material changes

app::init_logging consumes the existing builder's try_init result instead of panicking.
An already installed global caller subscriber keeps its filter and writer.
No new fallback diagnostic, public API, command dispatch, dependency or schema is added.
The CLI overview describes best-effort behavior and the partial log-bridge limitation.

## Validation and review evidence

Root inspected the immutable functional patch and all authored controls.
Three controls launch five isolated probe scenarios for fresh levels/stderr,
repeated initialization and the embedding caller's retained subscriber/writer.
Compiler, tests, subprocess probes, fmt, Clippy, schema/continuity engines,
CLI/native/platform/performance and release checks are NOT RUN.

## Blockers, risks, unknowns, and deferred work

Executable qualification is deferred. An ignored initialization error is not
a general rollback guarantee: the upstream log bridge may fail after tracing installs.
Full JSONL/redaction/span/overhead behavior and the owning pilot issues remain open.
Flow#15 is still proposed; this fix adopts no shared observability decision.

## Next dependency-ready work

Review this focused source repair, then run the authored controls when authorized.
Continue the full Flow#16 pilot separately; preserve final Flow#88 obligations.

## Parallel changes and reconciliation

No other open Renderflow PR was observed at the pre-PR check.
All previously merged Sonic/SVG/provider source and durable artifact identities remain unchanged.
This is a local bug repair, so no new ADR or old ADR ratification is asserted.

## Privacy and redaction

Only public code identities and synthetic logging markers are retained.
No credentials, local paths, private inputs or conversation details appear.

## Handoff update protocol

Refresh from the actual target/main/PR and executed evidence before the next handoff.
Record every deferred or limited check without converting source review into qualification.

## Compaction and supersession

Keep below240 lines and16384 UTF-8 bytes; let Git and work trackers retain history.
The [prior meter handoff](https://github.com/egohygiene/renderflow/blob/de675a39e6b8ac3b2a8425afeed73ec5cbc85366/CONTINUITY.md)
retains its original subject, source review and NOT RUN boundaries.
