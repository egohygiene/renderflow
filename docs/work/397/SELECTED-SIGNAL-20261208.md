# #397 selected v2 global meter projection

This source checkpoint extends the existing Sonic normalizer and deterministic
descriptions with one explicitly selected retained family. It does not complete
all of #397 or establish native/provider/release acceptance.

The producer contract is pinned to Aniflow
`d5290bef8ec77901010ac9e69be541fc122c21ac`:
[audio-signal-measurements/v2](https://github.com/egohygiene/aniflow/blob/d5290bef8ec77901010ac9e69be541fc122c21ac/docs/contracts/audio-signal-measurements-v2.schema.json),
[typed validation](https://github.com/egohygiene/aniflow/blob/d5290bef8ec77901010ac9e69be541fc122c21ac/src/audio_signal/types.rs)
and [current producer/manifest wiring](https://github.com/egohygiene/aniflow/blob/d5290bef8ec77901010ac9e69be541fc122c21ac/src/audio_signal/provider.rs).
Its PCM16 request remains an executable producer path; it is separate from
native signal v3, whose LUFS/LRA/true-peak fields remain unavailable.

The selected source is original 48 kHz mono/stereo PCM16 WAV. Renderflow's
existing WAV byte inspector supplies frame/channel/rate/data-span observations.
The normalizer hashes that PCM span without decoding or resampling, joins it to
the complete technical evidence and joins both upstream artifacts to the retained
manifest. Signal and technical implementation hashes must describe the same
producer binary. Provider/tool/command/method declarations remain unauthenticated.

Three facts retain the exact measured values or explicit unavailable states.
Finite unit/range, duration/gating/window, scope and producer status relationships
are checked. Other channel statistics, short-term and region payloads are
bounded/checked where required for those gates, then remain omitted/counts-only.
Descriptions are source-reported technical evidence, never normalization targets
or creative/compliance approval. Existing creative guidance excludes these facts.

No new engine, provider, model, sibling dependency or approval owner is introduced.
No architectural boundary changes, so this checkpoint adds no ADR or historical
ratification. Existing decisions and older dated #397 handoffs remain untouched.

Only an explicit `signal_context` selects mapping5/description3. Missing/null
selection omits the Rust/JSON field and keeps mapping4/description2, old summary
keys and previous opaque evidence handling. Current saved-bundle inspection uses
the same capture owner; it distinguishes retained integrity, current source and
unobserved provider state. Existing old bundle semantics are not reinterpreted.

Six synthetic integration controls are authored for numeric reports,
unavailable/silent values, twelve coherently rebound refusal mutations,
absent-selection compatibility, closed records and current-source readback.
Their tool and measurement declarations are synthetic; no meter was executed.
Proposed qualification commands, all **NOT RUN** here:

```sh
cargo test -p renderflow --test sonic_evidence signal:: --locked
cargo check --workspace --locked
cargo fmt --all -- --check
```

Apply the repository's ordinary schema/SDK checks to both changed Sonic schemas
when execution resumes. Source JSON parsing/local-reference inspection is not a
schema-engine pass. Compiler, tests, formatting, SDK/schema assembly, CLI,
provider/model/media/native/Mac and CI/release checks remain unexecuted.
#397 retains broader family/format/semantic coverage and actual acceptance;
#458/#419 and Flow #88 retain their recorded qualification scopes.
