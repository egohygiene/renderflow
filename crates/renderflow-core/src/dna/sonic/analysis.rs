//! A bounded projection of a pinned public Aniflow contract, not its complete
//! native semantic validator. No executable or arbitrary metadata path is used.

use super::facts::{Confidence, SonicFact};
use super::wav::WavInspection;
use crate::dna::{DnaDeterminism, DnaEvidenceOrigin};
use crate::evidence::files;
use crate::publication::local;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
mod notes;
mod stem;
mod signal;
pub(super) const SIGNAL_CONTRACT_PIN:&str=signal::CONTRACT_REVISION;
pub(super) const NATIVE_SIGNAL_CONTRACT_PIN:&str=signal::NATIVE_CONTRACT_REVISION;

pub const CONTRACT_PIN: &str = "8edb41e3a81ea0015e725144757f6efcb7d4fb0c";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ArtifactRef {
    pub id: String,
    pub sha256: String,
    pub byte_size: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Origin {
    numerator: u64,
    denominator: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StemIdentity {
    id: String,
    original_mix: ArtifactRef,
    relationship_evidence_id: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    artifact: ArtifactRef,
    stream_index: u32,
    sample_rate_hz: u32,
    channels: u32,
    frame_count: u64,
    origin: Origin,
    stem: Option<StemIdentity>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProviderRef {
    id: String,
    version: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Provider {
    id: String,
    provider: ProviderRef,
    implementation_sha256: String,
    configuration_sha256: String,
    tools: Vec<Value>,
    models: Value,
    license: Value,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Capability {
    capability: ProviderRef,
    status: String,
    provider_evidence_ids: Vec<String>,
    evidence_artifact_ids: Vec<String>,
    diagnostic_ids: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    channels: Vec<u32>,
    stem_id: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Provenance {
    class: DnaDeterminism,
    confidence: Confidence,
    provider_evidence_id: String,
    evidence_artifact_ids: Vec<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    id: String,
    capability_id: String,
    kind: String,
    value: Value,
    scope: Scope,
    provenance: Provenance,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameRange {
    start: u64,
    end: u64,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    id: String,
    range: FrameRange,
    label: String,
    provenance: Provenance,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Timeline {
    id: String,
    capability_id: String,
    kind: String,
    scope: Scope,
    events: Vec<Event>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Analysis {
    schema: String,
    status: String,
    source: Source,
    artifacts: Vec<ArtifactRef>,
    providers: Vec<Provider>,
    capabilities: Vec<Capability>,
    observations: Vec<Observation>,
    timelines: Vec<Value>,
    semantic_artifacts: Vec<Value>,
    excerpts: Vec<Value>,
    diagnostics: Vec<Value>,
    extensions: BTreeMap<String, Value>,
}

pub(super) struct Projection {
    pub status: String,
    pub facts: Vec<SonicFact>,
    pub scalar_count: usize,
    pub timeline_count: usize,
    pub note_count: usize,
    pub stem_count: usize,
    pub signal_count:Option<usize>,
    pub native_signal_count:Option<usize>,
    pub unprojected: Value,
}

fn status(value: &str) -> Result<()> {
    ensure!(
        matches!(
            value,
            "complete" | "partial" | "unavailable" | "unsupported" | "cancelled" | "failed"
        ),
        "sonic.aniflow.status"
    );
    Ok(())
}

pub(super) fn project(
    bytes: &[u8],
    source_sha256: &str,
    source_size: u64,
    pcm: WavInspection,
    pcm_sha256:&str,
    retained: &BTreeMap<String, (String, u64)>,
    payloads: &BTreeMap<&str, &[u8]>,
    selection: &super::recipe::AnalysisInput,
) -> Result<Projection> {
    if selection.signal_context.is_some() || selection.native_signal_context.is_some() {
        let shape:Value=local::parse(bytes)?;
        signal::manifest_shape(&shape)?;
        if selection.native_signal_context.is_some() {
            ensure!(shape["source"].get("stem").is_some(), "sonic.native_signal.source_stem_field");
            for row in shape["observations"].as_array().context("sonic.native_signal.observations")? {
                ensure!(row.is_object() && row["value"].is_object() && row["scope"].is_object()
                    && row["provenance"].is_object() && row["provenance"]["confidence"].is_object(),
                    "sonic.native_signal.observation_objects");
            }
        }
    }
    let value: Analysis = local::parse(bytes)?;
    ensure!(
        value.schema == "aniflow.audio-analysis/v1",
        "sonic.aniflow.schema"
    );
    status(&value.status)?;
    ensure!(
        value.source.artifact.sha256 == source_sha256
            && value.source.artifact.byte_size == source_size,
        "sonic.aniflow.source.changed"
    );
    ensure!(value.source.stream_index==0 && value.source.sample_rate_hz==pcm.sample_rate_hz && value.source.channels==u32::from(pcm.channels)
        && value.source.frame_count==pcm.frame_count && value.source.origin.numerator==0
        && value.source.origin.denominator==1,"sonic.aniflow.source.clock: only the selected exact zero-origin native WAV stream is admitted");
    ensure!(
        value.source.stem.is_some() == selection.stem_context.is_some(),
        "sonic.aniflow.stem.explicit_selection"
    );
    for count in [
        value.artifacts.len(),
        value.providers.len(),
        value.capabilities.len(),
        value.observations.len(),
        value.timelines.len(),
        value.semantic_artifacts.len(),
        value.excerpts.len(),
        value.diagnostics.len(),
        value.extensions.len(),
    ] {
        ensure!(count <= 256, "sonic.aniflow.count");
    }
    ensure!(
        !value.capabilities.is_empty(),
        "sonic.aniflow.capabilities.empty"
    );
    let mut artifacts = BTreeMap::new();
    local::identifier(&value.source.artifact.id)?;
    artifacts.insert(
        value.source.artifact.id.as_str(),
        (source_sha256, source_size),
    );
    if let Some(stem) = &value.source.stem {
        local::identifier(&stem.id)?;
        local::identifier(&stem.original_mix.id)?;
        local::identifier(&stem.relationship_evidence_id)?;
        files::digest(&stem.original_mix.sha256)?;
        ensure!(
            stem.original_mix.byte_size > 0
                && artifacts
                    .insert(
                        &stem.original_mix.id,
                        (&stem.original_mix.sha256, stem.original_mix.byte_size)
                    )
                    .is_none(),
            "sonic.aniflow.stem.original_mix"
        );
    }
    ensure!(
        value.artifacts.len() == retained.len(),
        "sonic.aniflow.evidence.membership"
    );
    for artifact in &value.artifacts {
        local::identifier(&artifact.id)?;
        files::digest(&artifact.sha256)?;
        ensure!(
            artifacts
                .insert(&artifact.id, (&artifact.sha256, artifact.byte_size))
                .is_none(),
            "sonic.aniflow.artifact.duplicate"
        );
        ensure!(
            retained.get(&artifact.id) == Some(&(artifact.sha256.clone(), artifact.byte_size)),
            "sonic.aniflow.evidence.changed"
        );
    }
    let mut providers = BTreeMap::new();
    for (index, provider) in value.providers.iter().enumerate() {
        local::identifier(&provider.id)?;
        local::identifier(&provider.provider.id)?;
        local::text(&provider.provider.version, 128)?;
        files::digest(&provider.implementation_sha256)?;
        files::digest(&provider.configuration_sha256)?;
        ensure!(
            provider.tools.len() <= 32
                && provider.models.is_object()
                && provider.license.is_object(),
            "sonic.aniflow.provider.shape"
        );
        // Pin large tool/model/license declarations once, rather than cloning
        // unbounded opaque metadata into every observation.
        let summary = json!({"id":provider.provider.id,"version":provider.provider.version,
            "implementation_sha256":provider.implementation_sha256,"configuration_sha256":provider.configuration_sha256,
            "tools_sha256":local::sha256(&serde_json::to_vec(&provider.tools)?),
            "models_sha256":local::sha256(&serde_json::to_vec(&provider.models)?),
            "license_sha256":local::sha256(&serde_json::to_vec(&provider.license)?),
            "manifest_pointer":format!("/providers/{index}"),"authority":"source_reported"});
        ensure!(
            providers.insert(provider.id.as_str(), summary).is_none(),
            "sonic.aniflow.provider.duplicate"
        );
    }
    let mut diagnostics = BTreeSet::new();
    for diagnostic in &value.diagnostics {
        let id = diagnostic
            .get("id")
            .and_then(Value::as_str)
            .context("sonic.aniflow.diagnostic.id")?;
        local::identifier(id)?;
        ensure!(diagnostics.insert(id), "sonic.aniflow.diagnostic.duplicate");
    }
    let mut capabilities = BTreeMap::new();
    for capability in &value.capabilities {
        status(&capability.status)?;
        local::text(&capability.capability.id, 128)?;
        local::text(&capability.capability.version, 128)?;
        refs(&capability.provider_evidence_ids, |id| {
            providers.contains_key(id)
        })?;
        refs(&capability.evidence_artifact_ids, |id| {
            artifacts.contains_key(id)
        })?;
        refs(&capability.diagnostic_ids, |id| diagnostics.contains(id))?;
        ensure!(
            capabilities
                .insert(capability.capability.id.as_str(), capability)
                .is_none(),
            "sonic.aniflow.capability.duplicate"
        );
    }
    let mut seen = BTreeSet::new();
    let mut facts = Vec::new();
    let manifest_sha256 = local::sha256(bytes);
    for (index, observation) in value.observations.iter().enumerate() {
        local::identifier(&observation.id)?;
        ensure!(
            seen.insert(observation.id.clone()),
            "sonic.aniflow.observation.duplicate"
        );
        let capability = capabilities
            .get(observation.capability_id.as_str())
            .context("sonic.aniflow.observation.capability")?;
        ensure!(
            matches!(capability.status.as_str(), "complete" | "partial"),
            "sonic.aniflow.unobserved.capability"
        );
        let provider = providers
            .get(observation.provenance.provider_evidence_id.as_str())
            .context("sonic.aniflow.observation.provider")?;
        ensure!(
            capability
                .provider_evidence_ids
                .contains(&observation.provenance.provider_evidence_id),
            "sonic.aniflow.provider.membership"
        );
        ensure!(
            !observation.provenance.evidence_artifact_ids.is_empty(),
            "sonic.aniflow.evidence.empty"
        );
        refs(&observation.provenance.evidence_artifact_ids, |id| {
            artifacts.contains_key(id)
                && capability
                    .evidence_artifact_ids
                    .iter()
                    .any(|candidate| candidate == id)
        })?;
        validate_scope(
            &observation.scope,
            pcm,
            value.source.stem.as_ref().map(|s| s.id.as_str()),
        )?;
        observation
            .provenance
            .confidence
            .validate(observation.provenance.class)?;
        let (dimension, expected_capability) = match observation.kind.as_str() {
            "sample_rate" => (
                "sonic.technical.sample_rate_hz",
                "aniflow/audio-technical-inspection",
            ),
            "channel_count" => (
                "sonic.technical.channels",
                "aniflow/audio-technical-inspection",
            ),
            "tempo" => ("sonic.rhythm.tempo_bpm", "aniflow/audio-musical-structure"),
            "key" => ("sonic.harmony.key", "aniflow/audio-musical-structure"),
            _ => anyhow::bail!("sonic.aniflow.observation.kind"),
        };
        ensure!(
            observation.capability_id == expected_capability,
            "sonic.aniflow.observation.kind_capability"
        );
        let scalar = observation
            .value
            .get("value")
            .context("sonic.aniflow.observation.value")?
            .clone();
        validate_value(
            &observation.kind,
            &observation.value,
            observation.provenance.class,
            pcm,
        )?;
        facts.push(SonicFact {id:format!("analysis.{manifest_sha256}.observation.{index}"),dimension:dimension.into(),value:scalar,
            origin:DnaEvidenceOrigin::SourceReported,class:observation.provenance.class,
            confidence:observation.provenance.confidence.clone(),
            evidence:json!({"manifest_sha256":manifest_sha256,"pointer":format!("/observations/{index}"),
                "native_observation_id":observation.id,"provider_declaration":provider,"channel_scope":observation.scope.channels,"stem_id":observation.scope.stem_id,
                "provider_authentication":"not_established","native_validation":"bounded_projection_only",
                "evidence_artifacts":observation.provenance.evidence_artifact_ids.iter().map(|id|{
                    let (sha256,size)=artifacts[id.as_str()];json!({"sha256":sha256,"size_bytes":size})}).collect::<Vec<_>>()}),
            correction_of:None});
    }
    let scalar_count = facts.len();
    let mut projected_timelines = 0;
    for (timeline_index, raw) in value.timelines.iter().enumerate() {
        // Admit only the existing musical family. Other temporal/semantic
        // families remain explicitly unprojected, with no extracted meaning.
        if raw.get("capability_id").and_then(Value::as_str)
            != Some("aniflow/audio-musical-structure")
        {
            continue;
        }
        let timeline: Timeline =
            serde_json::from_value(raw.clone()).context("sonic.aniflow.timeline.shape")?;
        local::identifier(&timeline.id)?;
        ensure!(
            seen.insert(timeline.id.clone()),
            "sonic.aniflow.timeline.duplicate"
        );
        let capability = capabilities
            .get(timeline.capability_id.as_str())
            .context("sonic.aniflow.timeline.capability")?;
        ensure!(
            matches!(capability.status.as_str(), "complete" | "partial"),
            "sonic.aniflow.timeline.unobserved"
        );
        validate_scope(
            &timeline.scope,
            pcm,
            value.source.stem.as_ref().map(|s| s.id.as_str()),
        )?;
        ensure!(
            matches!(
                timeline.kind.as_str(),
                "markers" | "disjoint_regions" | "overlapping_regions"
            ) && !timeline.events.is_empty()
                && timeline.events.len() <= 256
                && facts.len() + timeline.events.len() <= 500,
            "sonic.aniflow.timeline.bounds"
        );
        let mut previous: Option<&Event> = None;
        for (event_index, event) in timeline.events.iter().enumerate() {
            local::identifier(&event.id)?;
            local::text(&event.label, 4096)?;
            ensure!(
                seen.insert(event.id.clone()),
                "sonic.aniflow.event.duplicate"
            );
            ensure!(
                event.range.start < event.range.end && event.range.end <= pcm.frame_count,
                "sonic.aniflow.event.range"
            );
            ensure!(
                timeline.kind != "markers" || event.range.end - event.range.start == 1,
                "sonic.aniflow.event.marker"
            );
            if let Some(prior) = previous {
                ensure!(
                    (event.range.start, event.range.end, event.id.as_str())
                        > (prior.range.start, prior.range.end, prior.id.as_str()),
                    "sonic.aniflow.event.order"
                );
                ensure!(
                    timeline.kind == "overlapping_regions" || event.range.start >= prior.range.end,
                    "sonic.aniflow.event.overlap"
                );
            }
            let provenance = &event.provenance;
            let provider = providers
                .get(provenance.provider_evidence_id.as_str())
                .context("sonic.aniflow.event.provider")?;
            ensure!(
                capability
                    .provider_evidence_ids
                    .contains(&provenance.provider_evidence_id)
                    && !provenance.evidence_artifact_ids.is_empty(),
                "sonic.aniflow.event.authority"
            );
            refs(&provenance.evidence_artifact_ids, |id| {
                artifacts.contains_key(id)
                    && capability
                        .evidence_artifact_ids
                        .iter()
                        .any(|candidate| candidate == id)
            })?;
            provenance.confidence.validate(provenance.class)?;
            facts.push(SonicFact {id:format!("analysis.{manifest_sha256}.timeline.{timeline_index}.event.{event_index}"),dimension:"sonic.arrangement.reported_event".into(),
                value:json!({"label":event.label,"source_frame_range":{"start":event.range.start,"end":event.range.end},"sample_rate_hz":pcm.sample_rate_hz,"channel_scope":timeline.scope.channels,"stem_id":timeline.scope.stem_id,"timeline_kind":timeline.kind}),
                origin:DnaEvidenceOrigin::SourceReported,class:provenance.class,confidence:provenance.confidence.clone(),
                evidence:json!({"manifest_sha256":manifest_sha256,"pointer":format!("/timelines/{timeline_index}/events/{event_index}"),"native_timeline_id":timeline.id,
                    "native_event_id":event.id,"provider_declaration":provider,"provider_authentication":"not_established","native_validation":"bounded_projection_only",
                    "evidence_artifacts":provenance.evidence_artifact_ids.iter().map(|id|{let (sha256,size)=artifacts[id.as_str()];json!({"sha256":sha256,"size_bytes":size})}).collect::<Vec<_>>()}),correction_of:None});
            previous = Some(event);
        }
        projected_timelines += 1;
    }
    let timeline_count = facts.len() - scalar_count;
    let stem_count = if let Some(context) = &selection.stem_context {
        facts.push(stem::project(
            &value,
            context,
            payloads,
            &artifacts,
            &manifest_sha256,
            pcm,
        )?);
        1
    } else {
        0
    };
    let note_count = if let Some(context) = &selection.midi_context {
        let notes = notes::project(
            &value,
            context,
            payloads,
            &artifacts,
            &providers,
            &manifest_sha256,
            pcm,
            &mut seen,
        )?;
        let count = notes.len();
        ensure!(facts.len() + count <= 500, "sonic.facts.total_count");
        facts.extend(notes);
        count
    } else {
        0
    };
    let projected_semantics = if selection.midi_context.is_some() {
        1
    } else {
        0
    };
    let mut unprojected=json!({"timelines":value.timelines.len()-projected_timelines,
        "semantic_artifacts":value.semantic_artifacts.len()-projected_semantics,"excerpts":value.excerpts.len(),
        "diagnostics":value.diagnostics.len(),"extensions":value.extensions.len(),
        "scope":"Selected musical timelines and explicitly selected MIDI/stem context only; other temporal/semantic/excerpt payloads remain counts only."});
    let signal_count=if let Some(context)=&selection.signal_context {
        let projected=signal::project(&value,context,payloads,&artifacts,&manifest_sha256,pcm,pcm_sha256)?;
        let count=projected.facts.len();
        ensure!(facts.len()+count<=500,"sonic.facts.total_count");
        facts.extend(projected.facts);
        unprojected["selected_signal_omissions"]=projected.unprojected;
        unprojected["scope"]=json!("Selected musical/MIDI/stem context and explicitly selected v2 global meter values/statuses only; other temporal/semantic/excerpt/signal payloads remain counts only.");
        Some(count)
    }else{None};
    let native_signal_count = if let Some(context) = &selection.native_signal_context {
        ensure!(selection.signal_context.is_none(), "sonic.native_signal.exclusive_selection");
        let projected = signal::project_native(&value, context, payloads, &artifacts, &manifest_sha256, pcm, pcm_sha256)?;
        let count = projected.facts.len();
        ensure!(facts.len() + count <= 500, "sonic.facts.total_count");
        facts.extend(projected.facts);
        unprojected["selected_native_signal_omissions"] = projected.unprojected;
        unprojected["scope"] = json!("Selected context and explicit native-v3 channel statistics/unavailable meter states only; other signal timelines and semantics remain unprojected.");
        Some(count)
    } else { None };
    Ok(Projection {
        status: value.status,facts,scalar_count,timeline_count,note_count,stem_count,signal_count,native_signal_count,unprojected,
    })
}

fn refs(ids: &[String], exists: impl Fn(&str) -> bool) -> Result<()> {
    ensure!(ids.len() <= 256, "sonic.aniflow.refs.count");
    let mut unique = BTreeSet::new();
    for id in ids {
        local::identifier(id)?;
        ensure!(unique.insert(id) && exists(id), "sonic.aniflow.reference");
    }
    Ok(())
}

fn validate_scope(scope: &Scope, pcm: WavInspection, stem: Option<&str>) -> Result<()> {
    ensure!(
        !scope.channels.is_empty()
            && scope.channels.len() <= usize::from(pcm.channels)
            && scope.channels.iter().all(|c| *c < u32::from(pcm.channels))
            && scope.channels.windows(2).all(|w| w[0] < w[1])
            && scope.stem_id.as_deref() == stem,
        "sonic.aniflow.channel_scope"
    );
    Ok(())
}

fn validate_value(
    kind: &str,
    value: &Value,
    class: DnaDeterminism,
    pcm: WavInspection,
) -> Result<()> {
    let object = value.as_object().context("sonic.aniflow.value.object")?;
    let expected = if kind == "key" {
        vec!["kind", "value"]
    } else {
        vec!["kind", "unit", "value"]
    };
    ensure!(
        object.keys().map(String::as_str).collect::<BTreeSet<_>>()
            == expected.into_iter().collect(),
        "sonic.aniflow.value.fields"
    );
    match kind {
        "sample_rate" => ensure!(
            value["kind"] == "quantity"
                && value["unit"] == "hertz"
                && value["value"].as_f64() == Some(f64::from(pcm.sample_rate_hz))
                && class == DnaDeterminism::Deterministic,
            "sonic.aniflow.sample_rate"
        ),
        "channel_count" => ensure!(
            value["kind"] == "count"
                && value["unit"] == "channels"
                && value["value"].as_u64() == Some(u64::from(pcm.channels))
                && class == DnaDeterminism::Deterministic,
            "sonic.aniflow.channel_count"
        ),
        "tempo" => ensure!(
            value["kind"] == "quantity"
                && value["unit"] == "beats_per_minute"
                && value["value"]
                    .as_f64()
                    .is_some_and(|number| number > 0.0 && number <= 1000.0)
                && class != DnaDeterminism::Deterministic,
            "sonic.aniflow.tempo"
        ),
        "key" => {
            ensure!(
                value["kind"] == "label" && class != DnaDeterminism::Deterministic,
                "sonic.aniflow.key"
            );
            local::text(
                value["value"].as_str().context("sonic.aniflow.key.value")?,
                256,
            )?;
        }
        _ => anyhow::bail!("sonic.aniflow.kind"),
    }
    Ok(())
}
