# Native signal source checkpoint

Base: c8b8d8c9c3932efb182cb84dbe17d4053faf500c.
Issue: https://github.com/egohygiene/renderflow/issues/397.

Explicit native-v3 context joins exact retained audio/PCM/clock/precision and
technical/inspection/provider reports. Channel peak/RMS/crest facts retain
native ratios, silent reasons and finite float headroom. Loudness/LRA/true peak
and short-term meters remain explicitly unavailable. V2 and omitted-context
outputs keep their earlier identities and source paths.

Six generated-fixture controls and additive closed request fields are authored.
Static source/reference/blob/tree review is limited evidence; all compiler,
tests/format/Clippy/schema/native/media/producer/host execution remains NOT RUN.
No new decoder, analyzer, model/service, sibling dependency or approval.
ADR-0005 stays proposed/null; #397 and final Flow #88 stay open.

## Draft handoff — 2026-12-09

Draft: https://github.com/egohygiene/renderflow/pull/538. Review before the
separate Docling checkpoint https://github.com/egohygiene/renderflow/pull/539.
Both are unmerged and owning issues remain open; authored controls are NOT RUN.
