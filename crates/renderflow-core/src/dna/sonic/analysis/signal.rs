//! Explicit retained v2 loudness evidence. No media analysis or producer execution.
use super::*;
mod native;
pub(super) const NATIVE_CONTRACT_REVISION: &str = native::CONTRACT_REVISION;
use crate::dna::sonic::recipe::SignalContext;

pub(super) const CONTRACT_REVISION: &str = "d5290bef8ec77901010ac9e69be541fc122c21ac";
const CAPABILITY: &str = "aniflow/audio-signal-measurements";

#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool { id:String, version:String, sha256:String }
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Command { tool:String, arguments:Vec<String> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Component { id:String,version:String,revision:String,sha256:String,license:Value }
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
enum MeterValue { Measured{value:f64}, Unavailable{reason:String} }
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Measurement { unit:String,scope:Scope,value:MeterValue }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Channel { channel:u16,sample_peak_ratio:f64,rms_ratio:f64,sample_peak:Measurement,rms:Measurement,crest_factor:Measurement }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window { range:FrameRange,measurement:Measurement }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Region { channel:u16,range:FrameRange }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings { schema:String,silence_threshold_pcm:u16,minimum_silence_milliseconds:u32,clipping_threshold_pcm:u16 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    schema:String,source:Source,technical_artifact:ArtifactRef,inspection_analysis_artifact:ArtifactRef,
    provider:ProviderRef,implementation_sha256:String,configuration_sha256:String,provider_lock_sha256:String,
    tools:Vec<Tool>,settings:Settings,method:Value,commands:Vec<Command>,channels:Vec<Channel>,
    integrated_loudness:Measurement,loudness_range:Measurement,lra_threshold_lufs:f64,lra_qualifying_windows:u32,
    true_peak:Measurement,short_term_status:Value,short_term:Vec<Window>,
    silence_regions:Vec<Region>,clipping_regions:Vec<Region>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Technical {
    schema:String,source:ArtifactRef,provider:ProviderRef,implementation_sha256:String,configuration_sha256:String,
    provider_lock_sha256:String,tools:Vec<Tool>,container:String,codec:String,sample_format:String,stream_index:u32,
    sample_rate_hz:u32,channels:u16,frame_count:u64,duration:Origin,pcm_bitrate_bits_per_second:u64,
    pcm_sha256:String,decoded_pcm_sha256:String,decode_complete:bool,source_unchanged:bool,commands:Vec<Command>,
}
pub(super) struct Projected {pub facts:Vec<SonicFact>,pub unprojected:Value}

fn method()->Value {
    json!({"short_term_window_frames":144000,"short_term_hop_frames":4800,"integrated_minimum_frames":19200,
        "loudness_range_minimum_frames":2880000,"true_peak_padding_frames":4800,
        "loudness_range_minimum_gated_windows":10,"true_peak_max_sample_rate_hz":192000,
        "true_peak_target_sample_rate_hz":192000,"tool_summary_decimal_places":1,"short_term_decimal_places":3,
        "short_term_floor_lufs":-70,"true_peak_sample_peak_tolerance_millidecibels":200,
        "true_peak_algorithm":{"kind":"legacy_ebur128"}})
}
fn commands()->Vec<Command> {
    ["ebur128=metadata=1:peak=true:framelog=verbose,ametadata=print:key=lavfi.r128.S:file=-",
        "apad=pad_len=4800,ebur128=peak=true:framelog=verbose"].into_iter().map(|filter|Command {
        tool:"ffmpeg".into(),arguments:["-hide_banner","-nostdin","-nostats","-loglevel","info","-xerror",
        "-err_detect","explode","-threads","1","-protocol_whitelist","file,pipe","-i","{snapshot}",
        "-map","0:a:0","-vn","-sn","-dn","-af",filter,"-f","null","-"].into_iter().map(str::to_owned).collect()
    }).collect()
}
fn technical_commands(native:bool)->Vec<Command> {
    let entries=if native {"stream=index,codec_type,codec_name,sample_fmt,sample_rate,channels,bits_per_sample,bits_per_raw_sample,time_base,duration_ts,start_pts,bit_rate:format=format_name,nb_streams"}
        else{"stream=index,codec_type,codec_name,sample_fmt,sample_rate,channels,bits_per_sample,time_base,duration_ts,start_pts,bit_rate:format=format_name,nb_streams"};
    vec![
        Command{tool:"ffprobe".into(),arguments:["-v","error","-protocol_whitelist","file,pipe","-show_entries",entries,"-of","json","-i","{snapshot}"].into_iter().map(str::to_owned).collect()},
        Command{tool:"ffmpeg".into(),arguments:["-v","error","-nostdin","-xerror","-err_detect","explode","-threads","1",
            "-protocol_whitelist","file,pipe","-i","{snapshot}","-map","0:a:0","-vn","-sn","-dn",
            "-codec:a","pcm_s16le","-f","hash","-hash","sha256","pipe:1"].into_iter().map(str::to_owned).collect()}
    ]
}
fn reference<'a>(r:&ArtifactRef,artifacts:&BTreeMap<&str,(&str,u64)>,payloads:&'a BTreeMap<&str,&[u8]>,maximum:usize)->Result<&'a [u8]> {
    files::digest(&r.sha256)?;
    ensure!(r.byte_size>0 && r.byte_size<=maximum as u64
        && artifacts.get(r.id.as_str())==Some(&(r.sha256.as_str(),r.byte_size)),"sonic.signal.reference");
    let bytes=*payloads.get(r.id.as_str()).context("sonic.signal.payload_missing")?;
    ensure!(bytes.len() as u64==r.byte_size && local::sha256(bytes)==r.sha256,"sonic.signal.payload_changed");
    Ok(bytes)
}
fn object(value:&Value)->Result<()> {ensure!(value.is_object(),"sonic.signal.object");Ok(())}
fn source_shape(v:&Value)->Result<()> {
    for key in ["artifact","origin"] {object(&v[key])?;}
    object(v)?;
    Ok(())
}

pub(super) fn manifest_shape(v:&Value)->Result<()> {
    object(v)?;source_shape(&v["source"])?;
    for row in records(&v["artifacts"])? {object(row)?;}
    for row in records(&v["capabilities"])? {object(row)?;object(&row["capability"])?;}
    for row in records(&v["providers"])? {
        object(row)?;object(&row["provider"])?;
        for tool in records(&row["tools"])? {object(tool)?;}
    }
    Ok(())
}

fn measure_shape(v:&Value)->Result<()> {
    object(v)?;object(&v["scope"])?;object(&v["value"])?;
    ensure!(v["unit"].is_string() && v["value"]["kind"].is_string()
        && (v["value"].get("reason").is_none()||v["value"]["reason"].is_string()),"sonic.signal.measurement_shape");
    Ok(())
}
fn records(v:&Value)->Result<&Vec<Value>> {v.as_array().context("sonic.signal.records")}
fn report_shape(v:&Value)->Result<()> {
    object(v)?;source_shape(&v["source"])?;
    for key in ["technical_artifact","inspection_analysis_artifact","provider","settings","method","short_term_status"] {object(&v[key])?;}
    object(&v["method"]["true_peak_algorithm"])?;
    ensure!(v["short_term_status"]["kind"].is_string() && v["method"]["true_peak_algorithm"]["kind"].is_string(),"sonic.signal.enum_shape");
    for key in ["tools","commands"] {for row in records(&v[key])? {object(row)?;}}
    for key in ["integrated_loudness","loudness_range","true_peak"] {measure_shape(&v[key])?;}
    for row in records(&v["channels"])? {object(row)?;for key in ["sample_peak","rms","crest_factor"] {measure_shape(&row[key])?;}}
    for row in records(&v["short_term"])? {object(row)?;object(&row["range"])?;measure_shape(&row["measurement"])?;}
    for key in ["silence_regions","clipping_regions"] {for row in records(&v[key])? {object(row)?;object(&row["range"])?;}}
    Ok(())
}
fn provider<'a>(analysis:&'a Analysis,id:&str,native:&ProviderRef,implementation:&str,configuration:&str,tools:&[Tool])->Result<&'a Provider> {
    let rows=analysis.providers.iter().filter(|p|p.id==id).collect::<Vec<_>>();
    ensure!(rows.len()==1,"sonic.signal.provider_membership");
    let p=rows[0];
    ensure!(p.provider==*native && p.implementation_sha256==implementation
        && p.configuration_sha256==configuration && p.models==json!({"kind":"none_required"}) && p.license.is_object()
        && p.tools.len()==2 && tools.len()==2,"sonic.signal.provider_binding");
    for (index,(raw,tool)) in p.tools.iter().zip(tools).enumerate() {
        object(raw)?;let component:Component=serde_json::from_value(raw.clone())?;
        ensure!(tool.id==["ffmpeg","ffprobe"][index] && tool.version=="8.0.1"
            && component.id==tool.id && component.version==tool.version && component.revision==tool.version
            && component.sha256==tool.sha256 && component.license.is_object(),"sonic.signal.tool_binding");
        files::digest(&tool.sha256)?;
    }
    Ok(p)
}
fn capability<'a>(analysis:&'a Analysis,id:&str,provider:&str,required:&[&str])->Result<&'a Capability> {
    let rows=analysis.capabilities.iter().filter(|c|c.capability.id==id).collect::<Vec<_>>();
    ensure!(rows.len()==1,"sonic.signal.capability");
    let cap=rows[0];
    ensure!(matches!(cap.status.as_str(),"complete"|"partial") && cap.capability.version=="1.0.0"
        && cap.provider_evidence_ids==[provider.to_owned()],"sonic.signal.capability_provider");
    refs(&cap.evidence_artifact_ids,|id|required.contains(&id))?;
    ensure!(cap.evidence_artifact_ids.len()==required.len() && required.iter().all(|id|cap.evidence_artifact_ids.iter().any(|v|v==id)),
        "sonic.signal.required_evidence");
    Ok(cap)
}
fn measurement(m:&Measurement,unit:&str,scope:&Scope)->Result<()> {
    ensure!(m.unit==unit && &m.scope==scope,"sonic.signal.scope_or_unit");
    match &m.value {
        MeterValue::Measured{value}=>{
            let (minimum,maximum)=match unit {"decibels_full_scale"=>(-400.,0.),"decibels"|"loudness_units"=>(0.,400.),_ =>(-400.,24.)};
            ensure!(value.is_finite() && (minimum..=maximum).contains(value),"sonic.signal.numeric");
        },
        MeterValue::Unavailable{reason}=>ensure!(matches!(reason.as_str(),"silent_input"|"insufficient_duration"|"below_absolute_gate"|"below_measurement_floor"|"insufficient_gated_windows"),"sonic.signal.unavailable_reason"),
    }
    Ok(())
}
fn unavailable(m:&Measurement,reason:&str)->Result<()> {
    ensure!(matches!(&m.value,MeterValue::Unavailable{reason:r} if r==reason),"sonic.signal.unavailable_not_zero");
    Ok(())
}
fn near(m:&Measurement,value:f64)->Result<()> {
    ensure!(matches!(m.value,MeterValue::Measured{value:v} if (v-value).abs()<=1e-8),"sonic.signal.logarithm");Ok(())
}
fn measurements(report:&Report,pcm:WavInspection)->Result<()> {
    ensure!(report.channels.len()==usize::from(pcm.channels) && report.short_term.len()<=10000
        && report.lra_threshold_lufs.is_finite() && (-400.0..=24.0).contains(&report.lra_threshold_lufs),"sonic.signal.bounds");
    for (index,c) in report.channels.iter().enumerate() {
        ensure!(usize::from(c.channel)==index && c.sample_peak_ratio.is_finite() && c.rms_ratio.is_finite()
            && (0.0..=1.0).contains(&c.sample_peak_ratio) && (0.0..=1.0).contains(&c.rms_ratio)
            && c.rms_ratio<=c.sample_peak_ratio+1e-12 && (c.sample_peak_ratio==0.)==(c.rms_ratio==0.),"sonic.signal.channel");
        let scope=Scope{channels:vec![index as u32],stem_id:None};
        for (m,u) in [(&c.sample_peak,"decibels_full_scale"),(&c.rms,"decibels_full_scale"),(&c.crest_factor,"decibels")] {measurement(m,u,&scope)?;}
        if c.sample_peak_ratio==0. {for m in [&c.sample_peak,&c.rms,&c.crest_factor] {unavailable(m,"silent_input")?;}}
        else {near(&c.sample_peak,20.*c.sample_peak_ratio.log10())?;near(&c.rms,20.*c.rms_ratio.log10())?;near(&c.crest_factor,20.*(c.sample_peak_ratio/c.rms_ratio).log10())?;}
    }
    let scope=Scope{channels:(0..u32::from(pcm.channels)).collect(),stem_id:None};
    for (m,u) in [(&report.integrated_loudness,"loudness_units_full_scale"),(&report.loudness_range,"loudness_units"),(&report.true_peak,"decibels_true_peak")] {measurement(m,u,&scope)?;}
    let silent=report.channels.iter().all(|c|c.sample_peak_ratio==0.);
    if silent {unavailable(&report.integrated_loudness,"silent_input")?;}
    else if pcm.frame_count<19200 {unavailable(&report.integrated_loudness,"insufficient_duration")?;}
    else {ensure!(matches!(&report.integrated_loudness.value,MeterValue::Measured{value} if *value> -70.) ||
        matches!(&report.integrated_loudness.value,MeterValue::Unavailable{reason} if reason=="below_absolute_gate"),"sonic.signal.integrated_gate");}
    let expected=if pcm.frame_count<144000 {0}else{(pcm.frame_count-144000)/4800+1};
    ensure!(report.short_term.len() as u64==expected,"sonic.signal.window_count");
    let status=if expected==0 {json!({"kind":"unavailable","reason":"insufficient_duration"})}else{json!({"kind":"measured"})};
    ensure!(report.short_term_status==status,"sonic.signal.window_status");
    let mut qualifying=0u32;
    for (index,w) in report.short_term.iter().enumerate() {
        ensure!(w.range.start==index as u64*4800 && w.range.end==w.range.start+144000,"sonic.signal.window_clock");
        measurement(&w.measurement,"loudness_units_full_scale",&scope)?;
        match &w.measurement.value {
            MeterValue::Measured{value}=>{
                ensure!(!silent && *value>= -70.,"sonic.signal.window_floor");
                if *value>=(-69.999_f64).max(report.lra_threshold_lufs+0.1){qualifying+=1;}
            },
            MeterValue::Unavailable{reason}=>ensure!(reason=="silent_input" || (!silent && reason=="below_measurement_floor"),"sonic.signal.window_reason"),
        }
    }
    ensure!(qualifying==report.lra_qualifying_windows,"sonic.signal.lra_count");
    if silent {unavailable(&report.loudness_range,"silent_input")?;unavailable(&report.true_peak,"silent_input")?;}
    else {
        if pcm.frame_count<2880000 {unavailable(&report.loudness_range,"insufficient_duration")?;}
        else if qualifying<10 {unavailable(&report.loudness_range,"insufficient_gated_windows")?;}
        else {ensure!(matches!(report.loudness_range.value,MeterValue::Measured{..}),"sonic.signal.lra_available");}
        let maximum=report.channels.iter().map(|c|c.sample_peak_ratio).fold(0.0_f64,f64::max);
        ensure!(matches!(report.true_peak.value,MeterValue::Measured{value} if value>=20.*maximum.log10()-0.2),"sonic.signal.true_peak_underread");
    }
    for (regions,is_silence) in [(&report.silence_regions,true),(&report.clipping_regions,false)] {
        ensure!(regions.len()<=10000,"sonic.signal.region_count");let mut prior:Option<&Region>=None;
        for r in regions {
            ensure!(r.channel<pcm.channels && r.range.start<r.range.end && r.range.end<=pcm.frame_count
                && (!is_silence || r.range.end-r.range.start>=u64::from(report.settings.minimum_silence_milliseconds)*48),"sonic.signal.region");
            if let Some(p)=prior {ensure!((r.channel,r.range.start,r.range.end)>(p.channel,p.range.start,p.range.end)
                && (r.channel!=p.channel||r.range.start>p.range.end),"sonic.signal.region_order");}
            prior=Some(r);
        }
    }
    Ok(())
}
pub(super) fn project(value:&Analysis,selection:&SignalContext,payloads:&BTreeMap<&str,&[u8]>,
    artifacts:&BTreeMap<&str,(&str,u64)>,manifest:&str,pcm:WavInspection,pcm_sha256:&str)->Result<Projected> {
    ensure!(selection.artifact_id=="signal" && pcm.encoding=="pcm_s16le" && pcm.sample_rate_hz==48000
        && matches!(pcm.channels,1|2) && value.source.stem.is_none()
        && matches!(value.status.as_str(),"complete"|"partial"),"sonic.signal.selected_profile");
    let r=artifacts.get("signal").context("sonic.signal.artifact")?;
    let reference_value=ArtifactRef{id:"signal".into(),sha256:r.0.into(),byte_size:r.1};
    let bytes=reference(&reference_value,artifacts,payloads,8*1024*1024)?;
    let raw:Value=local::parse(bytes)?;report_shape(&raw)?;
    let report:Report=local::parse(bytes)?;
    ensure!(report.schema=="aniflow.audio-signal-measurements/v2" && report.source==value.source
        && report.source.artifact.id=="source_audio" && report.provider.id=="org.egohygiene.aniflow.audio-signal"
        && report.provider.version=="2.0.0" && report.method==method() && report.commands==commands()
        && report.technical_artifact.id=="technical" && report.inspection_analysis_artifact.id=="analysis"
        && report.settings.schema=="aniflow.audio-signal.configuration/v1" && report.settings.silence_threshold_pcm<=32768
        && (1..=600000).contains(&report.settings.minimum_silence_milliseconds)
        && (1..=32768).contains(&report.settings.clipping_threshold_pcm),"sonic.signal.report_profile");
    for digest in [&report.implementation_sha256,&report.configuration_sha256,&report.provider_lock_sha256] {files::digest(digest)?;}
    let cap=capability(value,CAPABILITY,"audio-signal-provider",&["source_audio","technical","analysis","signal"])?;
    let declaration=provider(value,"audio-signal-provider",&report.provider,&report.implementation_sha256,&report.configuration_sha256,&report.tools)?;
    let technical_bytes=reference(&report.technical_artifact,artifacts,payloads,1048576)?;
    let technical_raw:Value=local::parse(technical_bytes)?;object(&technical_raw)?;
    for key in ["source","provider","duration"] {object(&technical_raw[key])?;}
    for key in ["tools","commands"] {for row in records(&technical_raw[key])? {object(row)?;}}
    let technical:Technical=local::parse(technical_bytes)?;
    let native=technical.schema=="aniflow.audio-technical-inspection/v2";
    let mut a=pcm.frame_count;let mut b=48000u64;while b!=0 {let next=a%b;a=b;b=next;}
    ensure!(matches!(technical.schema.as_str(),"aniflow.audio-technical-inspection/v1"|"aniflow.audio-technical-inspection/v2")
        && technical.source==value.source.artifact && technical.provider.id=="org.egohygiene.aniflow.audio-inspection"
        && technical.provider.version==(if native {"2.0.0"}else{"1.0.0"}) && technical.container=="wav"
        && technical.codec=="pcm_s16le" && technical.sample_format=="s16" && technical.stream_index==0
        && technical.sample_rate_hz==48000 && technical.channels==pcm.channels && technical.frame_count==pcm.frame_count
        && technical.duration==(Origin{numerator:pcm.frame_count/a,denominator:48000/a})
        && technical.implementation_sha256==report.implementation_sha256
        && technical.pcm_bitrate_bits_per_second==48000*u64::from(pcm.channels)*16
        && technical.pcm_sha256==pcm_sha256 && technical.decoded_pcm_sha256==pcm_sha256
        && technical.decode_complete && technical.source_unchanged && technical.tools==report.tools
        && technical.commands==technical_commands(native),"sonic.signal.technical_binding");
    for digest in [&technical.implementation_sha256,&technical.configuration_sha256,&technical.provider_lock_sha256] {files::digest(digest)?;}
    let upstream_bytes=reference(&report.inspection_analysis_artifact,artifacts,payloads,8*1024*1024)?;
    let upstream_raw:Value=local::parse(upstream_bytes)?;manifest_shape(&upstream_raw)?;
    for key in ["artifacts","providers","capabilities"] {for row in records(&upstream_raw[key])? {object(row)?;}}
    let upstream:Analysis=local::parse(upstream_bytes)?;
    ensure!(upstream.schema=="aniflow.audio-analysis/v1" && upstream.status=="complete"
        && upstream.source==value.source && upstream.artifacts.len()==1 && upstream.artifacts[0]==report.technical_artifact,
        "sonic.signal.inspection_analysis");
    provider(&upstream,"audio-inspection-provider",&technical.provider,&technical.implementation_sha256,&technical.configuration_sha256,&technical.tools)?;
    let inspection_cap=capability(&upstream,"aniflow/audio-technical-inspection","audio-inspection-provider",&["source_audio","technical"])?;
    ensure!(inspection_cap.status=="complete" && inspection_cap.diagnostic_ids.is_empty(),"sonic.signal.inspection_complete");
    measurements(&report,pcm)?;
    let partial=report.channels.iter().any(|c|c.sample_peak_ratio==0.0)
        || [&report.integrated_loudness,&report.loudness_range,&report.true_peak].iter().any(|m|matches!(m.value,MeterValue::Unavailable{..}))
        || report.short_term_status!=json!({"kind":"measured"})
        || report.short_term.iter().any(|w|matches!(w.measurement.value,MeterValue::Unavailable{..}));
    ensure!(cap.status==(if partial {"partial"}else{"complete"}),"sonic.signal.capability_status");
    ensure!((value.status=="complete")==value.capabilities.iter().all(|c|c.status=="complete"),"sonic.signal.analysis_status");
    ensure!(value.status!="complete" || !value.diagnostics.iter().any(|d|d["severity"]=="error"),"sonic.signal.complete_diagnostics");
    let tools_sha256=local::sha256(&serde_json::to_vec(&declaration.tools)?);
    let mut facts=Vec::new();
    for (field,dimension,unit,m) in [
        ("integrated_loudness","sonic.technical.integrated_loudness_lufs","LUFS",&report.integrated_loudness),
        ("loudness_range","sonic.technical.loudness_range_lu","LU",&report.loudness_range),
        ("true_peak","sonic.technical.true_peak_dbtp","dBTP",&report.true_peak)] {
        let status=match &m.value {MeterValue::Measured{value}=>json!({"kind":"measured","value":value}),MeterValue::Unavailable{reason}=>json!({"kind":"unavailable","reason":reason})};
        facts.push(SonicFact{id:format!("analysis.{manifest}.signal.{field}"),dimension:dimension.into(),
            value:json!({"measurement":status,"unit":unit,"method":"EBU R128 / legacy_ebur128","channel_scope":m.scope.channels}),
            origin:DnaEvidenceOrigin::SourceReported,class:DnaDeterminism::Deterministic,confidence:Confidence::NotApplicable,
            evidence:json!({"manifest_sha256":manifest,"report_sha256":reference_value.sha256,"report_pointer":format!("/{field}"),
                "contract_revision":CONTRACT_REVISION,"source_sha256":value.source.artifact.sha256,"source_pcm_sha256":pcm_sha256,
                "source_sample_rate_hz":48000,"source_frame_count":pcm.frame_count,"channel_scope":m.scope.channels,
                "provider_lock_sha256":report.provider_lock_sha256,"technical_provider_lock_sha256":technical.provider_lock_sha256,
                "technical_sha256":report.technical_artifact.sha256,"inspection_analysis_sha256":report.inspection_analysis_artifact.sha256,
                "provider_declaration":{"id":report.provider.id,"version":report.provider.version,"implementation_sha256":report.implementation_sha256,"configuration_sha256":report.configuration_sha256,"tools_sha256":tools_sha256},
                "method_sha256":local::sha256(&serde_json::to_vec(&report.method)?),"commands_sha256":local::sha256(&serde_json::to_vec(&report.commands)?),
                "provider_authentication":"not_established","native_validation":"bounded_signal_projection_only; measurements_not_recomputed",
                "runtime_qualified":false,"compliance_or_quality_approval":"not_granted"}),correction_of:None});
    }
    Ok(Projected{facts,unprojected:json!({"channel_statistics":report.channels.len(),"short_term_windows":report.short_term.len(),
        "silence_regions":report.silence_regions.len(),"clipping_regions":report.clipping_regions.len(),
        "scope":"Only selected integrated loudness, LRA and true peak values/statuses are projected; no new timeline or musical inference."})})
}

pub(super) fn project_native(value: &Analysis, selection: &super::super::recipe::NativeSignalContext,
    payloads: &BTreeMap<&str, &[u8]>, artifacts: &BTreeMap<&str, (&str, u64)>,
    manifest: &str, pcm: WavInspection, pcm_sha256: &str) -> Result<Projected> {
    native::project(value, selection, payloads, artifacts, manifest, pcm, pcm_sha256)
}
