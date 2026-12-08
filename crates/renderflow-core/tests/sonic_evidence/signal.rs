//! Synthetic reported-meter graphs, not executed/analyzer qualification evidence.
use super::*;
use renderflow::dna::sonic::SignalContext;

fn wave48(frames:u32,silent:bool)->Vec<u8> {
    let size=frames*2;let mut b=b"RIFF".to_vec();b.extend((36+size).to_le_bytes());b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());b.extend(1u16.to_le_bytes());b.extend(1u16.to_le_bytes());
    b.extend(48000u32.to_le_bytes());b.extend(96000u32.to_le_bytes());b.extend(2u16.to_le_bytes());b.extend(16u16.to_le_bytes());
    b.extend(b"data");b.extend(size.to_le_bytes());
    for index in 0..frames {b.extend((if silent {0i16}else if index%2==0 {1000i16}else{-1000i16}).to_le_bytes());}
    b
}
fn tool_rows()->Value {json!([{"id":"ffmpeg","version":"8.0.1","sha256":"a".repeat(64)},{"id":"ffprobe","version":"8.0.1","sha256":"b".repeat(64)}])}
fn declaration(id:&str,provider:&str,version:&str,configuration:&str)->Value {
    let tools=tool_rows().as_array().unwrap().iter().map(|t|json!({"id":t["id"],"version":t["version"],"revision":t["version"],"sha256":t["sha256"],"license":{"kind":"unavailable","reason":"Synthetic declaration only"}})).collect::<Vec<_>>();
    json!({"id":id,"provider":{"id":provider,"version":version},"implementation_sha256":"1".repeat(64),"configuration_sha256":configuration,
        "tools":tools,"models":{"kind":"none_required"},"license":{"kind":"unavailable","reason":"Synthetic declaration only"}})
}
fn technical_commands()->Value {
    json!([
        {"tool":"ffprobe","arguments":["-v","error","-protocol_whitelist","file,pipe","-show_entries","stream=index,codec_type,codec_name,sample_fmt,sample_rate,channels,bits_per_sample,bits_per_raw_sample,time_base,duration_ts,start_pts,bit_rate:format=format_name,nb_streams","-of","json","-i","{snapshot}"]},
        {"tool":"ffmpeg","arguments":["-v","error","-nostdin","-xerror","-err_detect","explode","-threads","1","-protocol_whitelist","file,pipe","-i","{snapshot}","-map","0:a:0","-vn","-sn","-dn","-codec:a","pcm_s16le","-f","hash","-hash","sha256","pipe:1"]}
    ])
}
fn meter_commands()->Value {
    json!(["ebur128=metadata=1:peak=true:framelog=verbose,ametadata=print:key=lavfi.r128.S:file=-","apad=pad_len=4800,ebur128=peak=true:framelog=verbose"]
        .into_iter().map(|filter|json!({"tool":"ffmpeg","arguments":["-hide_banner","-nostdin","-nostats","-loglevel","info","-xerror","-err_detect","explode","-threads","1","-protocol_whitelist","file,pipe","-i","{snapshot}","-map","0:a:0","-vn","-sn","-dn","-af",filter,"-f","null","-"]})).collect::<Vec<_>>())
}
fn measure(unit:&str,value:Value)->Value {json!({"unit":unit,"scope":{"channels":[0],"stem_id":null},"value":value})}
fn measured(value:f64)->Value {json!({"kind":"measured","value":value})}
fn unavailable(reason:&str)->Value {json!({"kind":"unavailable","reason":reason})}
fn method()->Value {
    json!({"short_term_window_frames":144000,"short_term_hop_frames":4800,"integrated_minimum_frames":19200,"loudness_range_minimum_frames":2880000,"true_peak_padding_frames":4800,"loudness_range_minimum_gated_windows":10,"true_peak_max_sample_rate_hz":192000,"true_peak_target_sample_rate_hz":192000,"tool_summary_decimal_places":1,"short_term_decimal_places":3,"short_term_floor_lufs":-70,"true_peak_sample_peak_tolerance_millidecibels":200,"true_peak_algorithm":{"kind":"legacy_ebur128"}})
}
struct Case {input:PathBuf,recipe:SonicRecipe,technical:Value,upstream:Value,signal:Value,outer:Value}
impl Case {
    fn new(root:&Path,frames:u32,silent:bool)->Self {
        let (input,mut recipe)=fixture(root);
        let wave=wave48(frames,silent);fs::write(root.join("source.wav"),&wave).unwrap();recipe.audio.sha256=hash(&wave);
        let source=json!({"artifact":{"id":"source_audio","sha256":hash(&wave),"byte_size":wave.len()},"stream_index":0,"sample_rate_hz":48000,"channels":1,"frame_count":frames,"origin":{"numerator":0,"denominator":1},"stem":null});
        let technical= json!({"schema":"aniflow.audio-technical-inspection/v2","source":source["artifact"],"provider":{"id":"org.egohygiene.aniflow.audio-inspection","version":"2.0.0"},"implementation_sha256":"1".repeat(64),"configuration_sha256":"4".repeat(64),"provider_lock_sha256":"5".repeat(64),"tools":tool_rows(),"container":"wav","codec":"pcm_s16le","sample_format":"s16","stream_index":0,"sample_rate_hz":48000,"channels":1,"frame_count":frames,"duration":{"numerator":frames/48000,"denominator":1},"pcm_bitrate_bits_per_second":768000,"pcm_sha256":hash(&wave[44..]),"decoded_pcm_sha256":hash(&wave[44..]),"decode_complete":true,"source_unchanged":true,"commands":technical_commands()});
        let technical_cap=json!({"capability":{"id":"aniflow/audio-technical-inspection","version":"1.0.0"},"status":"complete","provider_evidence_ids":["audio-inspection-provider"],"evidence_artifact_ids":["source_audio","technical"],"diagnostic_ids":[]});
        let observations=vec![json!({"id":"sample-rate","capability_id":"aniflow/audio-technical-inspection","kind":"sample_rate","value":{"kind":"quantity","value":48000.0,"unit":"hertz"},"scope":{"channels":[0],"stem_id":null},"provenance":{"class":"deterministic","confidence":{"kind":"not_applicable"},"provider_evidence_id":"audio-inspection-provider","evidence_artifact_ids":["source_audio","technical"]}}),
            json!({"id":"channel-count","capability_id":"aniflow/audio-technical-inspection","kind":"channel_count","value":{"kind":"count","value":1,"unit":"channels"},"scope":{"channels":[0],"stem_id":null},"provenance":{"class":"deterministic","confidence":{"kind":"not_applicable"},"provider_evidence_id":"audio-inspection-provider","evidence_artifact_ids":["source_audio","technical"]}})];
        let upstream=json!({"schema":"aniflow.audio-analysis/v1","status":"complete","source":source,"artifacts":[],"providers":[declaration("audio-inspection-provider","org.egohygiene.aniflow.audio-inspection","2.0.0",&"4".repeat(64))],"capabilities":[technical_cap],"observations":observations,"timelines":[],"semantic_artifacts":[],"excerpts":[],"diagnostics":[],"extensions":{}});
        let ratio:f64=if silent {0.0}else{1000.0/32768.0};let db=if silent {0.0}else{20.0_f64*ratio.log10()};
        let value=if silent {unavailable("silent_input")}else{measured(db)};
        let window_count=if frames<144000 {0}else{(frames-144000)/4800+1};
        let windows=(0..window_count).map(|index|json!({"range":{"start":index*4800,"end":index*4800+144000},"measurement":measure("loudness_units_full_scale",if silent {unavailable("silent_input")}else{measured(-30.0)})})).collect::<Vec<_>>();
        let partial=silent || frames<2880000;
        let signal=json!({"schema":"aniflow.audio-signal-measurements/v2","source":source,"technical_artifact":{},"inspection_analysis_artifact":{},"provider":{"id":"org.egohygiene.aniflow.audio-signal","version":"2.0.0"},"implementation_sha256":"1".repeat(64),"configuration_sha256":"2".repeat(64),"provider_lock_sha256":"3".repeat(64),"tools":tool_rows(),"settings":{"schema":"aniflow.audio-signal.configuration/v1","silence_threshold_pcm":32,"minimum_silence_milliseconds":100,"clipping_threshold_pcm":32767},"method":method(),"commands":meter_commands(),
            "channels":[{"channel":0,"sample_peak_ratio":ratio,"rms_ratio":ratio,"sample_peak":measure("decibels_full_scale",value.clone()),"rms":measure("decibels_full_scale",value),"crest_factor":measure("decibels",if silent {unavailable("silent_input")}else{measured(0.0)})}],
            "integrated_loudness":measure("loudness_units_full_scale",if silent {unavailable("silent_input")}else{measured(-30.3)}),
            "loudness_range":measure("loudness_units",if silent {unavailable("silent_input")}else if frames<2880000 {unavailable("insufficient_duration")}else{measured(3.2)}),
            "lra_threshold_lufs":-50.0,"lra_qualifying_windows":if silent {0}else{window_count},
            "true_peak":measure("decibels_true_peak",if silent {unavailable("silent_input")}else{measured(-30.2)}),
            "short_term_status":if window_count==0 {unavailable("insufficient_duration")}else{json!({"kind":"measured"})},"short_term":windows,"silence_regions":[],"clipping_regions":[]});
        let mut outer=upstream.clone();outer["status"]=json!(if partial {"partial"}else{"complete"});
        outer["providers"].as_array_mut().unwrap().push(declaration("audio-signal-provider","org.egohygiene.aniflow.audio-signal","2.0.0",&"2".repeat(64)));
        outer["capabilities"].as_array_mut().unwrap().push(json!({"capability":{"id":"aniflow/audio-signal-measurements","version":"1.0.0"},"status":if partial {"partial"}else{"complete"},"provider_evidence_ids":["audio-signal-provider"],"evidence_artifact_ids":["source_audio","technical","analysis","signal"],"diagnostic_ids":[]}));
        recipe.analyses[0].signal_context=Some(SignalContext{artifact_id:"signal".into()});
        let mut value=Self{input,recipe,technical,upstream,signal,outer};value.save(root);value
    }
    fn save(&mut self,root:&Path) {
        let write=|name:&str,id:&str,value:&Value| {
            let bytes=serde_json::to_vec(value).unwrap();fs::write(root.join(name),&bytes).unwrap();
            (json!({"id":id,"sha256":hash(&bytes),"byte_size":bytes.len()}),FileInput{id:id.into(),path:name.into(),sha256:hash(&bytes)})
        };
        let (technical,technical_file)=write("technical.json","technical",&self.technical);
        self.upstream["artifacts"]=json!([technical.clone()]);self.signal["technical_artifact"]=technical.clone();
        let (upstream,upstream_file)=write("inspection-analysis.json","analysis",&self.upstream);
        self.signal["inspection_analysis_artifact"]=upstream.clone();
        let (signal,signal_file)=write("signal.json","signal",&self.signal);
        self.outer["artifacts"]=json!([technical,upstream,signal]);
        let bytes=serde_json::to_vec(&self.outer).unwrap();fs::write(root.join("analysis.json"),&bytes).unwrap();
        self.recipe.analyses[0].file.sha256=hash(&bytes);
        self.recipe.analyses[0].evidence_files=vec![technical_file,upstream_file,signal_file];
        save(&self.input,&self.recipe);
    }
}
#[test]
fn selected_global_meters_are_cited_source_reports_without_targets_or_approval() {
    let root=tempfile::tempdir().unwrap();let c=Case::new(root.path(),2_880_000,false);
    let source=fs::read(root.path().join("source.wav")).unwrap();
    let output=root.path().join("meter-bundle");sonic::build(&request(&c.input,&output),None,token()).unwrap();
    let dna=read(&output.join("sonic-dna.json"));let facts=dna["provider_extensions"]["renderflow.sonic"]["facts"].as_array().unwrap();
    let meter=facts.iter().filter(|f|f["dimension"].as_str().unwrap().starts_with("sonic.technical.")&&f["value"].get("measurement").is_some()).collect::<Vec<_>>();
    assert_eq!(meter.len(),3);
    for f in meter {assert_eq!(f["value"]["measurement"]["kind"],"measured");assert_eq!(f["evidence"]["runtime_qualified"],false);assert_eq!(f["evidence"]["compliance_or_quality_approval"],"not_granted");assert_eq!(f["evidence"]["source_pcm_sha256"],hash(&source[44..]));}
    let description=fs::read_to_string(output.join("audio-description.md")).unwrap();
    for expected in ["integrated loudness","loudness range","true peak","LUFS","dBTP","legacy_ebur128","not normalization targets"] {assert!(description.contains(expected),"{expected}");}
    let guidance=read(&output.join("prompt-guidance.json"));assert!(guidance["components"].as_array().unwrap().is_empty());
    assert_eq!(source,fs::read(root.path().join("source.wav")).unwrap());
}
#[test]
fn explicit_unavailable_meter_states_do_not_become_zero() {
    let root=tempfile::tempdir().unwrap();let c=Case::new(root.path(),48000,true);
    let output=root.path().join("silent");sonic::build(&request(&c.input,&output),None,token()).unwrap();
    let dna=read(&output.join("sonic-dna.json"));
    for f in dna["provider_extensions"]["renderflow.sonic"]["facts"].as_array().unwrap().iter().filter(|f|f["value"].get("measurement").is_some()) {
        assert_eq!(f["value"]["measurement"]["kind"],"unavailable");assert!(f["value"]["measurement"].get("value").is_none());
    }
}
#[test]
fn joined_false_profiles_units_methods_and_completion_are_refused_after_rebinding() {
    for mutation in 0..12 {
        let root=tempfile::tempdir().unwrap();let mut c=Case::new(root.path(),48000,false);
        match mutation {
            0=>c.signal["schema"]=json!("aniflow.audio-signal-measurements/v3"),
            1=>c.signal["method"]["true_peak_padding_frames"]=json!(0),
            2=>c.signal["commands"][0]["arguments"][0]=json!("-different"),
            3=>c.signal["true_peak"]["unit"]=json!("loudness_units"),
            4=>c.signal["integrated_loudness"]["value"]["value"]=Value::Null,
            5=>c.signal["integrated_loudness"]["scope"]["channels"]=json!([1]),
            6=>c.technical["implementation_sha256"]=json!("7".repeat(64)),
            7=>{c.technical["pcm_sha256"]=json!("0".repeat(64));c.technical["decoded_pcm_sha256"]=json!("0".repeat(64));},
            8=>c.outer["status"]=json!("complete"),
            9=>c.outer["capabilities"][1]["status"]=json!("complete"),
            10=>c.signal["provider"]["version"]=json!("1.0.0"),
            _=>c.outer["providers"][1]["tools"][0]["sha256"]=json!("9".repeat(64)),
        }
        if mutation==6 {c.upstream["providers"][0]["implementation_sha256"]=c.technical["implementation_sha256"].clone();}
        c.save(root.path());
        assert!(sonic::plan(&c.input,None,token()).is_err(),"accepted mutation {mutation}");
    }
}
#[test]
fn ignored_signal_bytes_preserve_old_omission_and_counts_only_behavior() {
    let root=tempfile::tempdir().unwrap();let mut c=Case::new(root.path(),48000,false);
    c.recipe.analyses[0].signal_context=None;
    c.signal["schema"]=json!("unprojected/foreign");c.signal["private_marker"]=json!("Never describe this opaque payload");
    c.save(root.path());
    let serialized=serde_json::to_value(&c.recipe).unwrap();assert!(serialized["analyses"][0].get("signal_context").is_none());
    let plan=sonic::plan(&c.input,None,token()).unwrap();
    assert!(plan.analyses[0].get("normalized_signal_facts").is_none());assert!(plan.analyses[0].get("signal_contract_revision").is_none());
    let output=root.path().join("legacy");sonic::build(&request(&c.input,&output),None,token()).unwrap();
    assert!(!fs::read_to_string(output.join("audio-description.md")).unwrap().contains("Never describe"));
}
#[test]
fn selected_json_records_are_closed_and_unavailable_is_not_a_numeric_success() {
    for mutation in 0..4 {
        let root=tempfile::tempdir().unwrap();let mut c=Case::new(root.path(),48000,true);
        match mutation {
            0=>c.signal["integrated_loudness"]["value"]=measured(0.0),
            1=>c.signal["unexpected"]=json!(true),
            2=>c.signal["true_peak"]=json!(["decibels_true_peak",{"channels":[0],"stem_id":null},{"kind":"unavailable","reason":"silent_input"}]),
            _=>{let mut raw=serde_json::to_value(&c.recipe).unwrap();raw["analyses"][0]["signal_context"]=json!(["signal"]);assert!(sonic::parse(&serde_json::to_vec(&raw).unwrap()).is_err());continue;},
        }
        c.save(root.path());assert!(sonic::plan(&c.input,None,token()).is_err(),"{mutation}");
    }
}
#[test]
fn retained_readback_checks_current_source_evidence_without_reobserving_meters() {
    let root=tempfile::tempdir().unwrap();let c=Case::new(root.path(),48000,false);
    let output=root.path().join("retained");sonic::build(&request(&c.input,&output),None,token()).unwrap();
    let receipt=hash(&fs::read(output.join("sonic-run.json")).unwrap());
    let query=sonic::readback::ReadbackRequest{schema_version:"renderflow.sonic-readback-request/v1".into(),directory:output.clone(),receipt_sha256:receipt,input:Some(c.input.clone())};
    let before=sonic::readback::inspect(&query,token()).unwrap();assert_eq!(before.source_state,"current");assert!(!before.runtime_qualified);assert_eq!(before.provider_state,"not_reobserved; retained declarations only");
    let saved=fs::read(output.join("sonic-dna.json")).unwrap();
    fs::write(root.path().join("signal.json"),b"changed original supplied evidence").unwrap();
    assert_eq!(sonic::readback::inspect(&query,token()).unwrap().source_state,"unavailable_or_changed");
    assert_eq!(saved,fs::read(output.join("sonic-dna.json")).unwrap());
}
