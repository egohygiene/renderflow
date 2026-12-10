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

fn native_case(root: &Path, format: &str, values: &[f32]) -> Case {
    use renderflow::dna::sonic::NativeSignalContext;
    let mut c = Case::new(root, 48_000, false);
    let (tag, bits, codec, sample_format, scale) = match format {
        "pcm16" => (1u16,16u16,"pcm_s16le","s16",32768.0),
        "pcm24" => (1u16,24u16,"pcm_s24le","s32",8388608.0),
        _ => (3u16,32u16,"pcm_f32le","flt",1.0),
    };
    let channels = values.len() as u16;
    let mut payload = Vec::new();
    for _ in 0..48_000 {
        for &value in values {
            match format {
                "pcm16" => payload.extend(((f64::from(value)*scale) as i16).to_le_bytes()),
                "pcm24" => payload.extend_from_slice(&((f64::from(value)*scale) as i32).to_le_bytes()[..3]),
                _ => payload.extend(value.to_le_bytes()),
            }
        }
    }
    let size = payload.len() as u32;
    let block = channels*(bits/8);
    let mut wave = b"RIFF".to_vec();
    wave.extend((36+size).to_le_bytes()); wave.extend(b"WAVEfmt ");
    wave.extend(16u32.to_le_bytes()); wave.extend(tag.to_le_bytes()); wave.extend(channels.to_le_bytes());
    wave.extend(48_000u32.to_le_bytes()); wave.extend((48_000*u32::from(block)).to_le_bytes());
    wave.extend(block.to_le_bytes()); wave.extend(bits.to_le_bytes());
    wave.extend(b"data"); wave.extend(size.to_le_bytes()); wave.extend_from_slice(&payload);
    fs::write(root.join("source.wav"), &wave).unwrap();
    c.recipe.audio.sha256 = hash(&wave);
    let mut source = c.signal["source"].clone();
    source["artifact"]["sha256"] = json!(hash(&wave));
    source["artifact"]["byte_size"] = json!(wave.len());
    source["channels"] = json!(channels);
    for target in [&mut c.signal, &mut c.upstream, &mut c.outer] {
        target["source"] = source.clone();
    }
    c.technical["source"] = source["artifact"].clone();
    c.technical["codec"] = json!(codec); c.technical["sample_format"] = json!(sample_format);
    c.technical["channels"] = json!(channels);
    c.technical["pcm_bitrate_bits_per_second"] = json!(48_000*u64::from(channels)*u64::from(bits));
    c.technical["pcm_sha256"] = json!(hash(&payload)); c.technical["decoded_pcm_sha256"] = json!(hash(&payload));
    for argument in c.technical["commands"][1]["arguments"].as_array_mut().unwrap() {
        if argument.as_str() == Some("pcm_s16le") { *argument = json!(codec); }
    }
    for target in [&mut c.upstream, &mut c.outer] {
        target["observations"][1]["value"]["value"] = json!(channels);
    }
    c.signal["schema"] = json!("aniflow.audio-signal-measurements/v3");
    c.signal["source_format"] = json!(format);
    c.signal["provider"]["version"] = json!("3.0.0");
    c.outer["providers"][1]["provider"]["version"] = json!("3.0.0");
    c.signal["settings"] = json!({"schema":"aniflow.audio-signal.configuration/v2",
        "silence_threshold_ratio":0.0009765625,"minimum_silence_milliseconds":100,"clipping_threshold_ratio":1.0});
    c.signal["method"] = json!({"algorithm":"aniflow.native-sample-statistics/v1",
        "full_scale_reference":scale,"accumulation":"compensated_f64_sum_of_squares"});
    c.signal["commands"] = json!([]);
    for key in ["lra_threshold_lufs","lra_qualifying_windows","short_term"] {
        c.signal.as_object_mut().unwrap().remove(key);
    }
    c.signal["channels"] = json!(values.iter().enumerate().map(|(index,value)| {
        let ratio = f64::from(value.abs());
        let measurement = |unit: &str, v: Value| json!({"unit":unit,"scope":{"channels":[index],"stem_id":null},"value":v});
        let scalar = if ratio == 0.0 {unavailable("silent_input")}else{measured(20.0*ratio.log10())};
        json!({"channel":index,"sample_peak_ratio":ratio,"rms_ratio":ratio,
            "sample_peak":measurement("decibels_full_scale",scalar.clone()),
            "rms":measurement("decibels_full_scale",scalar),
            "crest_factor":measurement("decibels",if ratio==0.0 {unavailable("silent_input")}else{measured(0.0)})})
    }).collect::<Vec<_>>());
    for (key,unit) in [("integrated_loudness","loudness_units_full_scale"),("loudness_range","loudness_units"),("true_peak","decibels_true_peak")] {
        c.signal[key] = json!({"unit":unit,"scope":{"channels":(0..channels).collect::<Vec<_>>(),"stem_id":null},
            "value":unavailable("unsupported_native_signal_profile")});
    }
    c.signal["short_term_status"] = unavailable("unsupported_native_signal_profile");
    c.signal["silence_regions"] = json!([]);
    c.signal["clipping_regions"] = json!(values.iter().enumerate().filter(|(_,v)|v.abs()>=1.0)
        .map(|(i,_)|json!({"channel":i,"range":{"start":0,"end":48000}})).collect::<Vec<_>>());
    c.recipe.analyses[0].signal_context = None;
    c.recipe.analyses[0].native_signal_context = Some(NativeSignalContext {
        artifact_id:"signal".into(), profile:"native-sample-statistics-v1".into(),
    });
    c.save(root);
    c
}
#[test]
fn selected_native_formats_project_channel_statistics_without_inventing_meters() {
    for (format,values) in [("pcm16",vec![0.25f32]),("pcm24",vec![0.25,-0.5]),("float32",vec![1.5,-0.5])] {
        let root=tempfile::tempdir().unwrap();
        let c=native_case(root.path(),format,&values);
        let before=fs::read(root.path().join("source.wav")).unwrap();
        let output=root.path().join("native-bundle");
        sonic::build(&request(&c.input,&output),None,token()).unwrap();
        let dna=read(&output.join("sonic-dna.json"));
        let facts=dna["provider_extensions"]["renderflow.sonic"]["facts"].as_array().unwrap();
        let selected=facts.iter().filter(|f|f["id"].as_str().unwrap().contains(".native_signal.")).collect::<Vec<_>>();
        assert_eq!(selected.len(),values.len()*3+3);
        let peak=selected.iter().find(|f|f["dimension"]=="sonic.technical.sample_peak_dbfs").unwrap();
        assert_eq!(peak["value"]["amplitude_ratio"],f64::from(values[0].abs()));
        if format=="float32" {assert!(peak["value"]["measurement"]["value"].as_f64().unwrap()>0.0);}
        for f in selected.iter().filter(|f| f["dimension"]=="sonic.technical.integrated_loudness_lufs" || f["dimension"]=="sonic.technical.true_peak_dbtp") {
            assert_eq!(f["value"]["measurement"]["kind"],"unavailable");
            assert_eq!(f["value"]["measurement"]["reason"],"unsupported_native_signal_profile");
            assert_eq!(f["evidence"]["runtime_qualified"],false);
        }
        let description=fs::read_to_string(output.join("audio-description.md")).unwrap();
        assert!(description.contains("finite float headroom"));
        assert!(description.contains("no loudness or true-peak measurement"));
        assert_eq!(before,fs::read(root.path().join("source.wav")).unwrap());
    }
}
#[test]
fn native_silent_and_tiny_float_statistics_preserve_reason_and_range() {
    for value in [0.0f32,1.0e-40] {
        let root=tempfile::tempdir().unwrap();
        let c=native_case(root.path(),"float32",&[value]);
        let plan=sonic::plan(&c.input,None,token()).unwrap();
        assert_eq!(plan.analyses[0]["normalized_native_signal_facts"],6);
        let output=root.path().join("native-extreme");
        sonic::build(&request(&c.input,&output),None,token()).unwrap();
        let dna=read(&output.join("sonic-dna.json"));
        let facts=dna["provider_extensions"]["renderflow.sonic"]["facts"].as_array().unwrap();
        let peak=facts.iter().find(|f|f["dimension"]=="sonic.technical.sample_peak_dbfs").unwrap();
        if value==0.0 {assert_eq!(peak["value"]["measurement"]["reason"],"silent_input");}
        else {assert!(peak["value"]["measurement"]["value"].as_f64().unwrap() < -400.0);}
    }
}
#[test]
fn rebound_native_false_profiles_and_source_precision_are_refused() {
    for mutation in 0..9 {
        let root=tempfile::tempdir().unwrap();
        let mut c=native_case(root.path(),"float32",&[1.5]);
        match mutation {
            0=>c.signal["source_format"]=json!("pcm24"),
            1=>c.signal["method"]["full_scale_reference"]=json!(32768.0),
            2=>c.signal["true_peak"]["value"]=measured(4.0),
            3=>c.technical["decoded_pcm_sha256"]=json!("9".repeat(64)),
            4=>c.outer["capabilities"][1]["status"]=json!("complete"),
            5=>c.signal["channels"][0]["sample_peak"]["scope"]["channels"]=json!([1]),
            6=>c.signal["commands"]=meter_commands(),
            7=>c.signal["clipping_regions"]=json!([{"channel":0,"range":{"start":0,"end":48001}}]),
            _=>c.signal["channels"][0]["rms_ratio"]=json!(2.0),
        }
        c.save(root.path());
        assert!(sonic::plan(&c.input,None,token()).is_err(),"{mutation}");
    }
}
#[test]
fn native_context_is_explicit_closed_and_excludes_legacy_meter_selection() {
    let root=tempfile::tempdir().unwrap();
    let c=native_case(root.path(),"pcm24",&[0.25]);
    for context in [json!(null),json!(["signal","native-sample-statistics-v1"]),
        json!({"artifact_id":"signal","profile":"unknown"}),
        json!({"artifact_id":"signal","profile":"native-sample-statistics-v1","approve":true})]
    {
        let mut raw=serde_json::to_value(&c.recipe).unwrap();
        raw["analyses"][0]["native_signal_context"]=context;
        assert!(sonic::parse(&serde_json::to_vec(&raw).unwrap()).is_err());
    }
    let mut raw=serde_json::to_value(&c.recipe).unwrap();
    raw["analyses"][0]["signal_context"]=json!({"artifact_id":"signal"});
    assert!(sonic::parse(&serde_json::to_vec(&raw).unwrap()).is_err());
}
#[test]
fn omitted_native_context_stays_unprojected_and_legacy_encoding_is_unchanged() {
    let root=tempfile::tempdir().unwrap();
    let mut c=native_case(root.path(),"pcm24",&[0.25]);
    c.recipe.analyses[0].native_signal_context=None;
    let raw=serde_json::to_value(&c.recipe).unwrap();
    assert!(raw["analyses"][0].get("native_signal_context").is_none());
    c.save(root.path());
    let plan=sonic::plan(&c.input,None,token()).unwrap();
    assert!(plan.analyses[0].get("normalized_native_signal_facts").is_none());
    assert!(plan.analyses[0].get("normalized_signal_facts").is_none());
}
#[test]
fn native_retained_readback_detects_changed_evidence_without_recomputing_statistics() {
    let root=tempfile::tempdir().unwrap();
    let c=native_case(root.path(),"float32",&[1.5]);
    let output=root.path().join("retained-native");
    sonic::build(&request(&c.input,&output),None,token()).unwrap();
    let dna=fs::read(output.join("sonic-dna.json")).unwrap();
    let query=sonic::readback::ReadbackRequest {schema_version:"renderflow.sonic-readback-request/v1".into(),
        directory:output.clone(),receipt_sha256:hash(&fs::read(output.join("sonic-run.json")).unwrap()),input:Some(c.input.clone())};
    assert_eq!(sonic::readback::inspect(&query,token()).unwrap().source_state,"current");
    fs::write(root.path().join("signal.json"),b"changed supplied native report").unwrap();
    assert_eq!(sonic::readback::inspect(&query,token()).unwrap().source_state,"unavailable_or_changed");
    assert_eq!(dna,fs::read(output.join("sonic-dna.json")).unwrap());
}
