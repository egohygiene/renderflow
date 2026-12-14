Current [final-review packet](../work/530/REVIEW-20261214.md) records exact source
and unknown measurements without selecting an adoption decision. The dated
implementation narrative below remains source evidence, not a reviewed default.

# Optional Docling evaluation

This is an explicitly selected **unqualified synthetic experiment**, separate
from ordinary builds, adapter selection and Flow publishing. It evaluates only
the bundled one-page PDF. It installs/downloads nothing and accepts no arbitrary
document path.

## Pinned upstream and dependencies

The source review pins official Docling **v2.157.0**, released 2026-12-08, at
[260458bef5e3c2ac86f5f960e220d7a27b8baea5](https://github.com/docling-project/docling/tree/260458bef5e3c2ac86f5f960e220d7a27b8baea5).
Its [MIT license](https://github.com/docling-project/docling/blob/260458bef5e3c2ac86f5f960e220d7a27b8baea5/LICENSE)
covers the project code, not a blanket grant over all dependencies/model weights.
No upstream implementation or model weights are vendored in Renderflow.

The official docling package is a meta-package depending on
docling-slim[standard]==2.157.0. The source declares Python >=3.10,<4.0 and
supports multiple document/audio/video input families. This checkpoint admits
**PDF only**, standard pipeline, CPU, one inference/parser thread, docling_parse,
accurate tables, no OCR/remote services/external plugins and placeholder pictures.
It does not claim coverage of upstream's other formats.

Python native libraries, docling-core, docling-parse, model inference libraries
and the selected layout/table weights are separate provisioning requirements.
Their transitive versions, hashes, licenses, platform binaries and full offline
behavior still require a real qualification pass. The version probe requires
exactly one "Docling version: 2.157.0" line; it does not authenticate that claim
or attest to the installed interpreter and transitive environment.

## Provisioning and explicit selection

A caller must already possess a trusted, pinned Unix Docling entrypoint, its
nonsecret dependency lock and model artifacts. No provisioning command is run
here. Network/model acquisition and model-license approval are later work.
The first checkpoint is unqualified on both Linux and macOS; Windows execution
is refused rather than advertised as supported.

Copy [the request template](../../examples/docling/evaluation.request.json.in)
to a private local configuration, replace every placeholder, and enumerate
**every selected model file** relative to the model root with its exact SHA-256
and byte size. The entrypoint and lock paths must be absolute. The entrypoint
must work in a cleared environment with PATH=/usr/bin:/bin, for example a
pre-provisioned virtual-environment console script with an absolute interpreter
shebang. There is no inherited Python path, proxy, API key or model-service setup.

The request is a closed, versioned document. Its enabled field must be true;
false refuses before reading paths. The selected model inventory is nonempty,
unique and bounded to 128 files, eight ASCII path components, 256 MiB per file
and 512 MiB total. Unlisted original model files are not passed to Docling.
Existing rooted capture checks copy only verified listed bytes into a new
temporary model tree. The fixture and staged model bytes are rechecked before
publication; original model files and the dependency lock are never rewritten.

When native execution is authorized later:

~~~sh
mkdir -p .cache/docling
renderflow docling evaluate \
  --request .cache/docling/selected.request.json \
  --output-dir .cache/docling/pilot-1
~~~

The output directory must not exist. There is no automatic retry or overwrite.
The SDK entry point is renderflow::docling::evaluate; the CLI only parses the
same request, supplies cancellation, invokes the SDK and prints its report.

## Evidence and limits

The original [PDF bytes](../../crates/renderflow-core/data/docling/pilot.pdf)
are authored synthetic content with a heading, ruled table and vector triangle.
Their content-addressed source artifact survives independently of derived output.
An existing native IntakeEngine inspection of those same bytes supplies the
baseline. It detects structure/formats; it is **not an equivalent semantic PDF
converter**, so its elapsed time is not a fair Docling performance score.

The process owner performs a bounded version probe (10 seconds), then one
conversion (the selected 1–300 second deadline). Captured stdout/stderr are
bounded to 64 KiB each and omitted from the public report. The expected JSON
output is size-polled by the same process owner, then read as a stable regular
file up to the selected 8 MiB bound. Cancellation applies to process execution
and publication; a cancellation does not publish an accepted receipt.

The environment directs caches to the temporary work tree and sets
HF_HUB_OFFLINE=1, TRANSFORMERS_OFFLINE=1 and telemetry opt-outs.
ProcessNetworkPolicy::Deny records intent. **These controls are not an OS network
sandbox**, a complete disk quota or an RSS limit. Missing artifacts may fail;
offline readiness must be measured separately. An entrypoint/lock digest is
not a reproducible-environment proof.

evaluation.json retains exact original/document/model-inventory and baseline
artifact identities, process termination/exit status and measured wall-clock
durations. Failed conversions/versions retain a failure packet when admission
and pins remain intact; the CLI returns nonzero. Admission, cancellation or
changed-input failures may leave no final packet. Publication failure may leave
a partial new directory without a receipt. Native path/permission errors remain
ordinary CLI diagnostics; the evaluation JSON omits private input locators.

A bounded partial projection accepts DoclingDocument major version 1 and
records its exact minor/patch version, one source page, page size, original item
JSON pointers, provenance indices, coordinate origin, boxes and upstream spans.
The original Docling binary_hash is not a SHA-256 binding or authentication;
the process's selected original bytes and the independent CAS digest supply
the Renderflow source reference. Empty provenance stays unlocalized, and
out-of-page boxes, rebound pointers, foreign source names/pages and duplicate
JSON fields refuse projection.

Presence of expected heading/table cell text or a picture region is a simple
observation, not semantic accuracy, grid/order fidelity or pixel quality.
An absent picture/table is reported as absent. OCR is disabled and picture
pixels are placeholders; semantic conversion losses still require review.
Peak RSS is unavailable (null), never a fabricated zero. Raw bounded upstream
JSON is retained even when its projection refuses; that private artifact and
the baseline JSON may include provider-local paths. Do not publish them blindly.

The CAS payloads are retained under artifacts/ and the existing publication
owner observes every published member before writing the final receipt.
A receipt is retained evidence, not proof of provider trust or current model
freshness. All packets keep adoption_decision=defer, offline_qualified=false,
runtime_qualified=false and release_ready=false.

## Adapter and Flow boundary

This experiment reuses ProcessExecutor, IntakeEngine, ArtifactStore and the
existing local publication owner. It does not add a second scheduler, an
implicit graph provider, a sibling-repository dependency or a default route.
If adopted after review, register a capability/tool/provider through the
existing ToolRegistry/AdapterCatalog and use ordinary artifact transforms.

The result already uses Renderflow's typed Artifact/source-lineage contract.
A later production integration must still expose the normal renderflow.run/v1,
renderflow.artifact-manifest/v1 and publication-verification contracts which
Flow's native Renderflow adapter currently consumes. Flow must not mistake this
evaluation packet for a verified published run. No Flow native route is enabled
by this checkpoint.

## Deferred qualification

The authored controls and commands in this checkpoint are **NOT RUN**. No
Docling binary, Python package, model, provider, build, test, linter or CI ran.
Before any adopt/adapt decision, run the fixture on a selected native host,
review true structure/table/figure losses against a suitable semantic baseline,
measure memory/resource/offline/failure behavior, qualify transitive runtime
and weight licenses, then review the provider contract. #530, #362 and Flow #88
retain those broader acceptance criteria.

## Source fixture comparison in report v2

Evaluation v2 includes a comparison bound to the exact original PDF and retained
Docling JSON digests. The same public `docling::compare_document` SDK entry can
project already retained bytes without invoking a provider. It reads those bytes
itself and preserves the existing bounded projection refusals.

For every localized table/picture prediction, the report retains its pointer,
provenance index, normalized PDF [left,bottom,right,top] box, independently
authored source box, and intersection-over-union. TOPLEFT coordinates are
converted using the declared612×792point source page. Multiple predictions and
missing localization remain visible; there is no best-match selection that
hides extra detections. Expected heading/table-cell text presence is separate.

An overlap of1 describes box agreement with this one authored fixture. It does
not establish table grid/order, image pixels, reading order, model usefulness or
general semantic accuracy. There is no acceptance threshold or adoption verdict.
Native intake remains a structural baseline without equivalent semantic output.
Peak RSS, installed dependency/model-license review, actual timing and real
Docling/native/offline qualification remain pending.

Two additional fixture-comparison controls are authored, **NOT RUN**. Current
evaluation output uses [v2](../../schemas/renderflow-docling-evaluation-v2.schema.json);
the original v1 schema remains unchanged.
