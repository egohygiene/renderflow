//! Explicit native-v3 source-statistics projection; no meter or media execution.
use super::*;
use crate::dna::sonic::recipe::NativeSignalContext;

pub(super) const CONTRACT_REVISION: &str = "fa1f39fb355704687b68ffa2b83480458ddb9213";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    schema: String,
    silence_threshold_ratio: f64,
    minimum_silence_milliseconds: u32,
    clipping_threshold_ratio: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeReport {
    schema: String,
    source: Source,
    source_format: String,
    technical_artifact: ArtifactRef,
    inspection_analysis_artifact: ArtifactRef,
    provider: ProviderRef,
    implementation_sha256: String,
    configuration_sha256: String,
    provider_lock_sha256: String,
    tools: Vec<Tool>,
    settings: Settings,
    method: Value,
    commands: Vec<Command>,
    channels: Vec<Channel>,
    integrated_loudness: Measurement,
    loudness_range: Measurement,
    true_peak: Measurement,
    short_term_status: Value,
    silence_regions: Vec<Region>,
    clipping_regions: Vec<Region>,
}
fn shape(v: &Value) -> Result<()> {
    object(v)?;
    source_shape(&v["source"])?;
    ensure!(v["source"].get("stem").is_some(), "sonic.native_signal.source_stem_field");
    for key in ["technical_artifact", "inspection_analysis_artifact", "provider", "settings", "method", "short_term_status"] {
        object(&v[key])?;
    }
    for key in ["tools", "commands"] {
        for row in records(&v[key])? { object(row)?; }
    }
    for key in ["integrated_loudness", "loudness_range", "true_peak"] { measure_shape(&v[key])?; ensure!(v[key]["scope"].get("stem_id").is_some(), "sonic.native_signal.scope_stem_field"); }
    for row in records(&v["channels"])? {
        object(row)?;
        for key in ["sample_peak", "rms", "crest_factor"] { measure_shape(&row[key])?; ensure!(row[key]["scope"].get("stem_id").is_some(), "sonic.native_signal.scope_stem_field"); }
    }
    for key in ["silence_regions", "clipping_regions"] {
        for row in records(&v[key])? { object(row)?; object(&row["range"])?; }
    }
    Ok(())
}
fn native_scalar(m: &Measurement, unit: &str, scope: &Scope, ratio: f64) -> Result<()> {
    ensure!(m.unit == unit && &m.scope == scope, "sonic.native_signal.scalar_scope");
    if ratio == 0.0 {
        unavailable(m, "silent_input")?;
    } else {
        let expected = 20.0 * ratio.log10();
        let minimum = if unit == "decibels" { 0.0 } else { -1200.0 };
        ensure!(expected.is_finite(), "sonic.native_signal.scalar_overflow");
        ensure!(matches!(&m.value, MeterValue::Measured { value }
            if value.is_finite() && (minimum..=1200.0).contains(value)
                && (*value - expected).abs() <= 1e-8), "sonic.native_signal.scalar_math");
    }
    Ok(())
}
fn native_regions(regions: &[Region], pcm: WavInspection, minimum: u64) -> Result<u64> {
    ensure!(regions.len() <= 10_000, "sonic.native_signal.region_count");
    let mut previous: Option<&Region> = None;
    let mut total = 0u64;
    for r in regions {
        ensure!(r.channel < pcm.channels && r.range.start < r.range.end
            && r.range.end <= pcm.frame_count && r.range.end - r.range.start >= minimum,
            "sonic.native_signal.region");
        if let Some(p) = previous {
            ensure!((r.channel, r.range.start, r.range.end) > (p.channel, p.range.start, p.range.end)
                && (r.channel != p.channel || r.range.start > p.range.end),
                "sonic.native_signal.region_order");
        }
        total = total.checked_add(r.range.end - r.range.start).context("sonic.native_signal.region_overflow")?;
        previous = Some(r);
    }
    Ok(total)
}
fn status_value(m: &Measurement) -> Value {
    match &m.value {
        MeterValue::Measured { value } => json!({"kind":"measured","value":value}),
        MeterValue::Unavailable { reason } => json!({"kind":"unavailable","reason":reason}),
    }
}
pub(super) fn project(
    value: &Analysis,
    selection: &NativeSignalContext,
    payloads: &BTreeMap<&str, &[u8]>,
    artifacts: &BTreeMap<&str, (&str, u64)>,
    manifest: &str,
    pcm: WavInspection,
    pcm_sha256: &str,
) -> Result<Projected> {
    ensure!(selection.artifact_id == "signal" && selection.profile == "native-sample-statistics-v1"
        && matches!(pcm.channels, 1 | 2) && value.source.stem.is_none()
        && value.status == "partial", "sonic.native_signal.selected_profile");
    let (source_format, codec, sample_format, full_scale) = match pcm.encoding {
        "pcm_s16le" => ("pcm16", "pcm_s16le", "s16", 32768.0),
        "pcm_s24le" => ("pcm24", "pcm_s24le", "s32", 8388608.0),
        "ieee_float32_le" => ("float32", "pcm_f32le", "flt", 1.0),
        _ => anyhow::bail!("sonic.native_signal.unsupported_sample_format"),
    };
    let r = artifacts.get("signal").context("sonic.native_signal.artifact")?;
    let selected = ArtifactRef { id: "signal".into(), sha256: r.0.into(), byte_size: r.1 };
    let bytes = reference(&selected, artifacts, payloads, 8 * 1024 * 1024)?;
    let raw: Value = local::parse(bytes)?;
    shape(&raw)?;
    let report: NativeReport = local::parse(bytes)?;
    ensure!(report.schema == "aniflow.audio-signal-measurements/v3"
        && report.source == value.source && report.source.artifact.id == "source_audio"
        && report.source_format == source_format
        && report.provider.id == "org.egohygiene.aniflow.audio-signal" && report.provider.version == "3.0.0"
        && report.technical_artifact.id == "technical" && report.inspection_analysis_artifact.id == "analysis"
        && report.commands.is_empty()
        && report.method == json!({"algorithm":"aniflow.native-sample-statistics/v1",
            "full_scale_reference":full_scale,"accumulation":"compensated_f64_sum_of_squares"}),
        "sonic.native_signal.report_profile");
    let settings = &report.settings;
    ensure!(settings.schema == "aniflow.audio-signal.configuration/v2"
        && settings.silence_threshold_ratio.is_finite() && (0.0..=1.0).contains(&settings.silence_threshold_ratio)
        && settings.clipping_threshold_ratio.is_finite() && settings.clipping_threshold_ratio > 0.0
        && settings.clipping_threshold_ratio <= 1.0 && (1..=600_000).contains(&settings.minimum_silence_milliseconds),
        "sonic.native_signal.settings");
    for pin in [&report.implementation_sha256, &report.configuration_sha256, &report.provider_lock_sha256] { files::digest(pin)?; }
    let cap = capability(value, CAPABILITY, "audio-signal-provider", &["source_audio", "technical", "analysis", "signal"])?;
    ensure!(cap.status == "partial", "sonic.native_signal.unavailable_capability");
    let declaration = provider(value, "audio-signal-provider", &report.provider,
        &report.implementation_sha256, &report.configuration_sha256, &report.tools)?;
    let technical_bytes = reference(&report.technical_artifact, artifacts, payloads, 1_048_576)?;
    let technical_raw: Value = local::parse(technical_bytes)?;
    object(&technical_raw)?;
    for key in ["source", "provider", "duration"] { object(&technical_raw[key])?; }
    for key in ["tools", "commands"] { for row in records(&technical_raw[key])? { object(row)?; } }
    let technical: Technical = local::parse(technical_bytes)?;
    let mut a = pcm.frame_count;
    let mut b = u64::from(pcm.sample_rate_hz);
    while b != 0 { let remainder = a % b; a = b; b = remainder; }
    let mut commands = technical_commands(true);
    for command in &mut commands {
        for argument in &mut command.arguments {
            if argument.as_str() == "pcm_s16le" { *argument = codec.into(); }
        }
    }
    ensure!(technical.schema == "aniflow.audio-technical-inspection/v2"
        && technical.source == value.source.artifact
        && technical.provider.id == "org.egohygiene.aniflow.audio-inspection" && technical.provider.version == "2.0.0"
        && technical.container == "wav" && technical.codec == codec && technical.sample_format == sample_format
        && technical.stream_index == 0 && technical.sample_rate_hz == pcm.sample_rate_hz
        && technical.channels == pcm.channels && technical.frame_count == pcm.frame_count
        && technical.duration == (Origin { numerator: pcm.frame_count/a, denominator: u64::from(pcm.sample_rate_hz)/a })
        && technical.implementation_sha256 == report.implementation_sha256
        && technical.pcm_bitrate_bits_per_second == u64::from(pcm.sample_rate_hz)*u64::from(pcm.channels)*u64::from(pcm.bits_per_sample)
        && technical.pcm_sha256 == pcm_sha256 && technical.decoded_pcm_sha256 == pcm_sha256
        && technical.decode_complete && technical.source_unchanged && technical.tools == report.tools
        && technical.commands == commands, "sonic.native_signal.technical_binding");
    for pin in [&technical.implementation_sha256, &technical.configuration_sha256, &technical.provider_lock_sha256] { files::digest(pin)?; }
    let upstream_bytes = reference(&report.inspection_analysis_artifact, artifacts, payloads, 8*1024*1024)?;
    let upstream_raw: Value = local::parse(upstream_bytes)?;
    manifest_shape(&upstream_raw)?;
    ensure!(upstream_raw["source"].get("stem").is_some(), "sonic.native_signal.inspection_stem_field");
    let upstream: Analysis = local::parse(upstream_bytes)?;
    ensure!(upstream.schema == "aniflow.audio-analysis/v1" && upstream.status == "complete"
        && upstream.source == value.source && upstream.artifacts.len() == 1
        && upstream.artifacts[0] == report.technical_artifact, "sonic.native_signal.inspection_analysis");
    provider(&upstream, "audio-inspection-provider", &technical.provider,
        &technical.implementation_sha256, &technical.configuration_sha256, &technical.tools)?;
    let inspection = capability(&upstream, "aniflow/audio-technical-inspection",
        "audio-inspection-provider", &["source_audio", "technical"])?;
    ensure!(inspection.status == "complete" && inspection.diagnostic_ids.is_empty(), "sonic.native_signal.inspection_complete");
    let scope = Scope { channels: (0..u32::from(pcm.channels)).collect(), stem_id: None };
    for (m, unit) in [(&report.integrated_loudness,"loudness_units_full_scale"),
        (&report.loudness_range,"loudness_units"),(&report.true_peak,"decibels_true_peak")] {
        ensure!(m.unit == unit && m.scope == scope, "sonic.native_signal.meter_scope");
        unavailable(m, "unsupported_native_signal_profile")?;
    }
    ensure!(report.short_term_status == json!({"kind":"unavailable","reason":"unsupported_native_signal_profile"}),
        "sonic.native_signal.no_short_term_meter");
    ensure!(report.channels.len() == usize::from(pcm.channels), "sonic.native_signal.channels");
    let maximum = if source_format == "float32" { f64::from(f32::MAX) } else { 1.0 };
    let tools_sha256 = local::sha256(&serde_json::to_vec(&declaration.tools)?);
    let evidence = json!({"manifest_sha256":manifest,"report_sha256":selected.sha256,
        "contract_revision":CONTRACT_REVISION,"source_sha256":value.source.artifact.sha256,
        "source_pcm_sha256":pcm_sha256,"source_sample_rate_hz":pcm.sample_rate_hz,"source_frame_count":pcm.frame_count,
        "provider_lock_sha256":report.provider_lock_sha256,"technical_provider_lock_sha256":technical.provider_lock_sha256,
        "technical_sha256":report.technical_artifact.sha256,"inspection_analysis_sha256":report.inspection_analysis_artifact.sha256,
        "provider_declaration":{"id":report.provider.id,"version":report.provider.version,
            "implementation_sha256":report.implementation_sha256,"configuration_sha256":report.configuration_sha256,
            "tools_sha256":tools_sha256},"method_sha256":local::sha256(&serde_json::to_vec(&report.method)?),
        "provider_authentication":"not_established","native_validation":"bounded_native_statistics_projection; sample_statistics_not_recomputed",
        "runtime_qualified":false,"compliance_or_quality_approval":"not_granted"});
    let mut facts = Vec::new();
    for (index, c) in report.channels.iter().enumerate() {
        ensure!(usize::from(c.channel) == index && c.sample_peak_ratio.is_finite() && c.rms_ratio.is_finite()
            && (0.0..=maximum).contains(&c.sample_peak_ratio) && (0.0..=maximum).contains(&c.rms_ratio)
            && c.rms_ratio <= c.sample_peak_ratio*(1.0+1e-12)
            && (c.sample_peak_ratio == 0.0) == (c.rms_ratio == 0.0), "sonic.native_signal.ratios");
        let scope = Scope {channels: vec![index as u32], stem_id: None};
        let crest = if c.rms_ratio == 0.0 {0.0} else {c.sample_peak_ratio/c.rms_ratio};
        for (field, dimension, unit, ratio, measurement) in [
            ("sample_peak","sonic.technical.sample_peak_dbfs","decibels_full_scale",c.sample_peak_ratio,&c.sample_peak),
            ("rms","sonic.technical.rms_dbfs","decibels_full_scale",c.rms_ratio,&c.rms),
            ("crest_factor","sonic.technical.crest_factor_db","decibels",crest,&c.crest_factor),
        ] {
            native_scalar(measurement, unit, &scope, ratio)?;
            let mut reference = evidence.clone();
            reference["report_pointer"] = json!(format!("/channels/{index}/{field}"));
            reference["channel_scope"] = json!(scope.channels);
            facts.push(SonicFact {id:format!("analysis.{manifest}.native_signal.{index}.{field}"),dimension:dimension.into(),
                value:json!({"measurement":status_value(measurement),"unit":if unit=="decibels" {"dB"}else{"dBFS"},
                    "amplitude_ratio":ratio,"channel_scope":scope.channels,"source_format":source_format,"method":"aniflow.native-sample-statistics/v1"}),
                origin:DnaEvidenceOrigin::SourceReported,class:DnaDeterminism::Deterministic,
                confidence:Confidence::NotApplicable,evidence:reference,correction_of:None});
        }
    }
    for (field, dimension, unit, measurement) in [
        ("integrated_loudness","sonic.technical.integrated_loudness_lufs","LUFS",&report.integrated_loudness),
        ("loudness_range","sonic.technical.loudness_range_lu","LU",&report.loudness_range),
        ("true_peak","sonic.technical.true_peak_dbtp","dBTP",&report.true_peak),
    ] {
        let mut reference = evidence.clone();
        reference["report_pointer"] = json!(format!("/{field}"));
        reference["channel_scope"] = json!(scope.channels);
        facts.push(SonicFact {id:format!("analysis.{manifest}.native_signal.{field}"),dimension:dimension.into(),
            value:json!({"measurement":status_value(measurement),"unit":unit,"channel_scope":scope.channels,
                "method":"aniflow.native-sample-statistics/v1"}),
            origin:DnaEvidenceOrigin::SourceReported,class:DnaDeterminism::Deterministic,
            confidence:Confidence::NotApplicable,evidence:reference,correction_of:None});
    }
    let minimum = (u64::from(settings.minimum_silence_milliseconds)*u64::from(pcm.sample_rate_hz)).div_ceil(1000);
    let silence_frames = native_regions(&report.silence_regions, pcm, minimum)?;
    let clipping_frames = native_regions(&report.clipping_regions, pcm, 1)?;
    Ok(Projected { facts, unprojected: json!({
        "silence_regions":report.silence_regions.len(),"clipping_regions":report.clipping_regions.len(),
        "silence_channel_frames":silence_frames,"clipping_threshold_channel_frames":clipping_frames,
        "short_term_loudness":"unsupported_native_signal_profile",
        "scope":"Bound channel statistics and explicit unavailable meter states; validated region summaries are source-reported counts/frames, not listening, distortion or quality proof. No detailed signal timeline is emitted."
    }) })
}
