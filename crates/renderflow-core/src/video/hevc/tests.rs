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
        "chapters":[], "streams":[v,{"index":1,"codec_type":"audio","codec_name":"aac","disposition":{"attached_pic":0}}],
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
