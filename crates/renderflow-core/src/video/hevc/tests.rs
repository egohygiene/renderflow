use super::*;
use serde_json::json;

fn software() -> Preset { Preset::Software { version: 1, crf: 22 } }

#[test]
fn preset_versions_keep_encoder_options_and_literal_paths_separate() -> Result<()> {
    let input = Path::new("/video/one 夢 $(x).mp4");
    let output = Path::new("/video/next.mp4");
    let sw: Preset = serde_json::from_value(json!({"id":"hevc-software-quality","version":1}))?;
    let mac: Preset = serde_json::from_value(json!({"id":"hevc-macos-quality","version":1,"pixel_format":"p010le"}))?;
    let soft = sw.encoder()?;
    assert_eq!(soft, software().encoder()?);
    assert!(!soft.iter().any(|arg| arg == "-q:v"));
    let hardware = mac.encoder()?;
    assert!(hardware.iter().any(|arg| arg == "65"));
    assert!(!hardware.iter().any(|arg| arg.contains("x265") || arg == "-crf"));
    #[cfg(unix)]
    {
        let args = arguments(input, output, sw)?;
        assert_eq!(args.iter().filter(|a| a.as_str() == "/video/one 夢 $(x).mp4").count(), 1);
        assert!(args.iter().any(|arg| arg == "scale=trunc(iw/2)*2:trunc(ih/2)*2"));
        assert!(arguments(input, input, sw).is_err());
    }
    assert!(serde_json::from_value::<Preset>(json!({"id":"hevc-macos-quality","version":1})).is_err());
    assert!(serde_json::from_value::<Preset>(json!({"id":"hevc-software-quality","version":1,"quality":80})).is_err());
    assert!(Preset::Software { version: 1, crf: 52 }.encoder().is_err());
    assert!(Preset::Software { version: 2, crf: 22 }.encoder().is_err());
    Ok(())
}

fn probe(candidate: bool) -> serde_json::Value {
    let mut v = json!({
        "index":0, "codec_type":"video","codec_name":"h264","pix_fmt":"yuv420p",
        "width":1280,"height":720,"disposition":{"attached_pic":0},"field_order":"progressive",
        "sample_aspect_ratio":"1:1","color_space":"bt709","color_transfer":"bt709",
        "color_primaries":"bt709","color_range":"tv","duration":"1","nb_read_frames":"1"
    });
    if candidate {
        v["codec_name"] = json!("hevc");
        v["pix_fmt"] = json!("yuv420p10le");
        v["codec_tag_string"] = json!("hvc1");
    }
    json!({
        "format":{"format_name":"mov,mp4,m4a","duration":"1"},
        "chapters":[], "streams":[v,{"index":1,"codec_type":"audio","codec_name":"aac",
            "channels":2,"sample_rate":"48000","duration":"1","disposition":{"attached_pic":0}}],
        "packets":[{"stream_index":0,"pts_time":"0","data_hash":format!("SHA256:{}", "a".repeat(64))},
                   {"stream_index":1,"pts_time":"0","data_hash":format!("SHA256:{}", "b".repeat(64))}]
    })
}

#[test]
fn reject_unsupported_or_changed_media() -> Result<()> {
    let source = serde_json::from_value(probe(false))?;
    let target = serde_json::from_value(probe(true))?;
    inspect::admit(&source, software(), false)?;
    inspect::admit(&target, software(), true)?;
    assert_eq!(inspect::compare(&source, &target)?, 1);
    for (key, value) in [("width", json!(721)), ("color_transfer", json!("smpte2084")),
                         ("codec_tag_string", json!("hev1")), ("pix_fmt", json!("yuv420p"))] {
        let mut v = probe(true);
        v["streams"][0][key] = value;
        assert!(inspect::admit(&serde_json::from_value(v)?, software(), true).is_err());
    }
    let mut v = probe(false);
    v["streams"][1]["codec_name"] = json!("opus");
    assert!(inspect::admit(&serde_json::from_value(v)?, software(), false).is_err());
    for (index, key, value) in [(0, "pts_time", json!("0.01")), (1, "data_hash", json!("other"))] {
        let mut v = probe(true);
        v["packets"][index][key] = value;
        assert!(inspect::compare(&source, &serde_json::from_value(v)?).is_err());
    }
    let mut silent = probe(false);
    silent["streams"].as_array_mut().context("streams")?.pop();
    silent["packets"].as_array_mut().context("packets")?.pop();
    inspect::admit(&serde_json::from_value(silent)?, software(), false)?;
    Ok(())
}

#[test]
fn reject_partial_or_invalid_packet_evidence() -> Result<()> {
    for (key, value) in [("channels", json!(0)), ("sample_rate", json!("invalid")), ("duration", json!("0"))] {
        let mut v = probe(false);
        v["streams"][1][key] = value;
        assert!(inspect::admit(&serde_json::from_value(v)?, software(), false).is_err());
    }
    let mut v = probe(true);
    v["packets"][0]["data_hash"] = json!(format!("SHA256:{}", "z".repeat(64)));
    assert!(inspect::admit(&serde_json::from_value(v)?, software(), true).is_err());
    let mut v = probe(false);
    v["packets"].as_array_mut().context("packets")?.pop();
    assert!(inspect::admit(&serde_json::from_value(v)?, software(), false).is_err());
    let mut v = probe(false);
    v["streams"][0]["nb_read_frames"] = json!("2");
    assert!(inspect::admit(&serde_json::from_value(v)?, software(), false).is_err());
    Ok(())
}

#[test]
fn allow_video_reordering_but_keep_packet_clocks_and_copied_streams_exact() -> Result<()> {
    let mut left = probe(false);
    let mut right = probe(true);
    for v in [&mut left, &mut right] {
        v["streams"][0]["nb_read_frames"] = json!("2");
        let packets = v["packets"].as_array_mut().context("packets")?;
        for index in 0..2 {
            packets.push(json!({"stream_index":index,"pts_time":"0.5",
                "data_hash":format!("SHA256:{}", "c".repeat(64))}));
        }
    }
    let source = serde_json::from_value(left)?;
    inspect::admit(&source, software(), false)?;
    right["packets"].as_array_mut().context("packets")?.swap(0, 2);
    let candidate = serde_json::from_value(right.clone())?;
    inspect::admit(&candidate, software(), true)?;
    assert_eq!(inspect::compare(&source, &candidate)?, 2);
    let reject = |v| -> Result<()> {
        let changed = serde_json::from_value(v)?;
        inspect::admit(&changed, software(), true)?;
        assert!(inspect::compare(&source, &changed).is_err());
        Ok(())
    };
    let mut v = right.clone();
    v["packets"].as_array_mut().context("packets")?.swap(1, 3);
    reject(v)?;
    let mut v = right.clone();
    v["streams"][1]["duration"] = json!("0.98");
    reject(v)?;
    let mut v = right.clone();
    v["format"]["duration"] = json!("1.02");
    reject(v)?;
    let mut v = right.clone();
    v["packets"][0]["pts_time"] = json!("0");
    reject(v)?;
    right["streams"][1]["extradata_hash"] = json!(format!("SHA256:{}", "e".repeat(64)));
    reject(right)
}

#[test]
fn subtitle_packets_with_the_same_time_retain_source_order() -> Result<()> {
    let mut left = probe(false);
    let mut right = probe(true);
    for v in [&mut left, &mut right] {
        v["streams"].as_array_mut().context("streams")?.push(json!({
            "index":2,"codec_type":"subtitle","codec_name":"mov_text","disposition":{"attached_pic":0}
        }));
        for label in ["a", "b"] {
            v["packets"].as_array_mut().context("packets")?.push(json!({
                "stream_index":2,"pts_time":"0","duration_time":"0.25","data_hash":format!("SHA256:{}", label.repeat(64))
            }));
        }
    }
    let source = serde_json::from_value(left)?;
    inspect::admit(&source, software(), false)?;
    let target = serde_json::from_value(right.clone())?;
    inspect::admit(&target, software(), true)?;
    assert_eq!(inspect::compare(&source, &target)?, 1);
    right["packets"].as_array_mut().context("packets")?.swap(2, 3);
    assert!(inspect::compare(&source, &serde_json::from_value(right)?).is_err());
    Ok(())
}

#[test]
fn cancellation_and_platform_refusal_precede_opening_media() {
    let token = ProcessCancellationToken::new();
    let source = Path::new("/missing.mp4");
    #[cfg(not(target_os = "macos"))]
    {
        let preset = Preset::Mac { version: 1, quality: 65, pixel_format: HardwareFormat::Nv12 };
        assert!(check_candidate(source, preset, &token).unwrap_err().to_string().contains("unavailable"));
    }
    token.cancel();
    assert!(check_candidate(source, software(), &token).unwrap_err().to_string().contains("cancelled"));
}

#[test]
fn export_commit_is_exclusive_and_refuses_stale_or_cancelled_candidates() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let parent = dir.path().canonicalize()?;
    let scratch = parent.join("candidate.mp4");
    let output = parent.join("new 夢.mp4");
    let token = ProcessCancellationToken::new();
    fs::write(&scratch, b"validated fixture")?;
    let digest = local::regular_digest(&scratch)?;
    let cancelled = ProcessCancellationToken::new();
    cancelled.cancel();
    assert!(local::publish(&scratch, &output, &digest, &cancelled).is_err());
    assert!(local::publish(&scratch, &output, &"0".repeat(64), &token).is_err());
    assert!(!output.exists());
    local::destination(&output)?;
    fs::write(&output, b"other writer")?;
    assert!(local::publish(&scratch, &output, &digest, &token).is_err());
    assert_eq!(fs::read(&output)?, b"other writer");
    let saved = parent.join("saved.mp4");
    local::publish(&scratch, &saved, &digest, &token)?;
    fs::remove_file(&scratch)?;
    assert_eq!(local::regular_digest(&saved)?, digest);
    assert!(local::destination(&saved).is_err());
    assert!(local::destination(&parent.join("other.mov")).is_err());
    assert!(local::destination(Path::new("relative.mp4")).is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn dangling_output_links_remain_owned_by_the_original_writer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let parent = dir.path().canonicalize()?;
    let link = parent.join("dangling.mp4");
    let missing = parent.join("missing.mp4");
    std::os::unix::fs::symlink(&missing, &link)?;
    assert!(local::destination(&link).is_err());
    assert_eq!(fs::read_link(&link)?, missing);
    assert!(!missing.exists());
    Ok(())
}

#[test]
fn ordered_multi_track_evidence_and_caption_ends_are_checked() -> Result<()> {
    let mut input = probe(false);
    let mut output = probe(true);
    for value in [&mut input, &mut output] {
        value["format"]["tags"] = json!({"title":"private title","encoder":"muxer"});
        let mut audio = value["streams"][1].clone();
        audio["index"] = json!(2);
        let streams = value["streams"].as_array_mut().context("streams")?;
        streams.push(audio);
        streams.push(json!({"index":3, "codec_type":"subtitle", "codec_name":"mov_text",
            "disposition":{"attached_pic":0}, "tags":{"language":"eng"}}));
        let packets = value["packets"].as_array_mut().context("packets")?;
        packets.push(json!({"stream_index":2, "pts_time":"0", "data_hash":format!("SHA256:{}", "c".repeat(64))}));
        packets.push(json!({"stream_index":3, "pts_time":"0.1", "duration_time":"0.3",
            "data_hash":format!("SHA256:{}", "d".repeat(64))}));
    }
    let before = serde_json::from_value(input)?;
    inspect::admit(&before, software(), false)?;
    let after = serde_json::from_value(output.clone())?;
    inspect::admit(&after, software(), true)?;
    let (_, measured) = inspect::measure(&before, &after)?;
    assert_eq!(measured.preserved_tags, 2);
    assert_eq!(measured.tracks.len(), 4);
    assert_eq!(measured.tracks[3].source_codec, "mov_text");
    assert!(!serde_json::to_string(&measured)?.contains("private title"));
    for (start, duration) in [("0.1","0.302"), ("0.1009","0.3009")] {
        let mut altered = output.clone();
        altered["packets"][3]["pts_time"] = json!(start);
        altered["packets"][3]["duration_time"] = json!(duration);
        assert!(inspect::measure(&before, &serde_json::from_value(altered)?).is_err());
    }
    let mut dropped = output.clone();
    dropped["streams"][3]["tags"] = json!({});
    assert!(inspect::measure(&before, &serde_json::from_value(dropped)?).is_err());
    output["packets"][3].as_object_mut().context("packet")?.remove("duration_time");
    assert!(inspect::admit(&serde_json::from_value(output)?, software(), true).is_err());
    Ok(())
}

#[test]
fn reject_unsupported_mapping_before_encoding() -> Result<()> {
    let mut second = probe(false);
    let mut copy = second["streams"][0].clone();
    copy["index"] = json!(2);
    second["streams"].as_array_mut().context("streams")?.push(copy);
    second["packets"].as_array_mut().context("packets")?.push(json!({
        "stream_index":2,"pts_time":"0","data_hash":format!("SHA256:{}", "e".repeat(64))
    }));
    assert!(inspect::admit(&serde_json::from_value(second)?, software(), false).is_err());
    for (field, changed) in [
        ("codec_type",json!("data")), ("codec_type",json!("attachment")),
        ("disposition",json!({"attached_pic":1})), ("sample_aspect_ratio",json!("8:9")),
        ("side_data_list",json!([{"rotation":90}])), ("height",json!(719)),
        ("tags",json!(["untagged"])),
    ] {
        let mut input = probe(false);
        input["streams"][0][field] = changed;
        assert!(inspect::admit(&serde_json::from_value(input)?, software(), false).is_err());
    }
    let mut input = probe(false);
    input["chapters"] = json!([{"start_time":"0"}]);
    assert!(inspect::admit(&serde_json::from_value(input)?, software(), false).is_err());
    Ok(())
}

#[test]
fn v2_is_opt_in_and_serializes_actual_comparisons() -> Result<()> {
    let source = serde_json::from_value(probe(false))?;
    let mut changed = probe(true);
    changed["packets"][1]["pts_time"] = json!("0.0005");
    let target = serde_json::from_value(changed)?;
    inspect::admit(&source, software(), false)?;
    inspect::admit(&target, software(), true)?;
    let (frames, measurements) = inspect::measure(&source, &target)?;
    let receipt = CandidateCheck {
        schema:"renderflow.hevc-export/v1", preset:software(), ffmpeg:"ffmpeg".into(),
        ffprobe:"ffprobe".into(), ffmpeg_sha256:"a".repeat(64), ffprobe_sha256:"b".repeat(64),
        source:"/source.mp4".into(), output:Some("/copy.mp4".into()),
        checks:["container","faststart","hevc_hvc1","packet_timing","copied_streams","decode"],
        source_sha256:"c".repeat(64), candidate_sha256:"d".repeat(64), argv_sha256:"e".repeat(64),
        frames, streams:2, decoded_pixel_format:"yuv420p10le", published:true,
    };
    let v1 = serde_json::to_value(&receipt)?;
    assert_eq!(v1.as_object().context("receipt")?.len(), 16);
    let v2 = serde_json::to_value(detailed(receipt, measurements))?;
    assert_eq!(v2.as_object().context("receipt")?.len(), 23);
    assert_eq!(v2["schema"], "renderflow.hevc-export/v2");
    assert_eq!(v2["fallback"], "none");
    assert_eq!(v2["release_qualified"], false);
    assert_eq!(v2["measurements"]["tracks"][1]["max_pts_delta_us"], 500);
    assert_eq!(v2["measurements"]["tracks"][0]["source_codec"], "h264");
    assert_eq!(v2["measurements"]["tracks"][0]["output_codec"], "hevc");
    assert_eq!(v2["measurements"]["width"], 1280);
    assert_eq!(v2["measurements"]["color_primaries"], "bt709");
    Ok(())
}

#[test]
fn interrupted_or_failed_encode_discards_only_its_stage() -> Result<()> {
    for interrupt in [false, true] {
        let root = tempfile::tempdir()?;
        let parent = root.path().canonicalize()?;
        let original = parent.join("original 夢.mp4");
        let sibling = parent.join(".renderflow-hevc-other");
        let output = parent.join("output.mp4");
        fs::write(&original, vec![17; 300_000])?;
        fs::create_dir(&sibling)?;
        fs::write(sibling.join("keep"), b"unrelated")?;
        let before = local::regular_digest(&original)?;
        let token = ProcessCancellationToken::new();
        let mut touched = None;
        let result: Result<()> = local::with_stage(Some(&parent), &token, |stage| {
            touched = Some(stage.to_owned());
            let snapshot = stage.join("source.mp4");
            local::snapshot(&original, &snapshot, &token)?;
            assert_eq!(local::regular_digest(&snapshot)?, before);
            let partial = stage.join("candidate.mp4");
            fs::write(&partial, b"incomplete")?;
            if !interrupt { anyhow::bail!("simulated child failure"); }
            token.cancel();
            assert!(local::snapshot(&original, &stage.join("again"), &token).is_err());
            local::publish(&partial, &output, &local::regular_digest(&partial)?, &token)
        });
        assert!(result.is_err());
        assert!(!touched.expect("created private stage").exists());
        assert!(!output.exists());
        assert_eq!(local::regular_digest(&original)?, before);
        assert_eq!(fs::read(sibling.join("keep"))?, b"unrelated");
        assert_eq!(fs::read_dir(parent)?.count(), 2);
    }
    Ok(())
}

#[test]
fn successful_stage_cleanup_keeps_the_exclusive_link() -> Result<()> {
    let root = tempfile::tempdir()?;
    let parent = root.path().canonicalize()?;
    let output = parent.join("kept 夢.mp4");
    let token = ProcessCancellationToken::new();
    local::with_stage(Some(&parent), &token, |stage| {
        let candidate = stage.join("candidate.mp4");
        fs::write(&candidate, b"verified bytes")?;
        local::publish(&candidate, &output, &local::regular_digest(&candidate)?, &token)
    })?;
    assert_eq!(fs::read_dir(parent)?.count(), 1);
    assert_eq!(fs::read(output)?, b"verified bytes");
    Ok(())
}
