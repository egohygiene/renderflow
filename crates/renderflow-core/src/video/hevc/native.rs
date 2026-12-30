//! Explicit local trials only. All sources and destinations are disposable.
//! These require real tools and stay out of the default test run.
use super::*;
use std::path::PathBuf;

fn software() -> Preset {
    Preset::Software { version: 1, crf: 22 }
}

#[derive(Clone, Copy)]
enum Case {
    Multiple,
    Odd,
    IncompatibleAudio,
}

fn generate(
    root: &Path, tools: &Tools, case: Case, token: &ProcessCancellationToken,
) -> Result<PathBuf> {
    let mut args = strings(&["-nostdin", "-v", "error", "-xerror", "-n", "-f", "lavfi", "-i"]);
    args.push(match case {
        Case::Odd => "testsrc=size=321x241:rate=24:duration=2,format=yuv444p",
        _ => "testsrc2=size=320x240:rate=24:duration=2",
    }.to_owned());
    let name = match case {
        Case::Multiple => {
            let caption = root.join("timed text 夢.srt");
            fs::write(&caption, "1\n00:00:00,000 --> 00:00:02,000\nCaption test\n\n")?;
            args.extend(strings(&[
                "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo:d=2",
                "-f", "lavfi", "-i", "anullsrc=r=48000:cl=mono:d=2",
                "-protocol_whitelist", "file", "-f", "srt", "-i", path_text(&caption)?,
                "-map", "0:v:0", "-map", "1:a:0", "-map", "2:a:0", "-map", "3:s:0",
                "-c:a", "aac", "-c:s", "mov_text", "-metadata", "title=Fixture title",
                "-metadata:s:a:0", "language=eng", "-metadata:s:a:1", "language=fra",
                "-metadata:s:s:0", "language=eng",
            ]));
            "two tracks and captions 夢.mp4"
        }
        Case::Odd => {
            args.extend(strings(&["-map", "0:v:0"]));
            "odd dimensions.mp4"
        }
        Case::IncompatibleAudio => {
            args.extend(strings(&[
                "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo:d=2",
                "-map", "0:v:0", "-map", "1:a:0", "-c:a", "alac",
            ]));
            "incompatible audio.mp4"
        }
    };
    let file = root.join(name);
    args.extend(strings(&[
        "-c:v", "libx264", "-preset", "fast", "-bf", "0", "-threads:v", "1",
        "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709",
        "-color_range", "tv", "-movflags", "+faststart", "-fs", "8388608",
        "-f", "mp4", path_text(&file)?,
    ]));
    run(&tools.ffmpeg, args, token, 60)?;
    inspect::container(&file, true)?;
    Ok(file)
}

fn no_stage_left(root: &Path) -> Result<()> {
    for entry in fs::read_dir(root)? {
        ensure!(!entry?.file_name().to_string_lossy().starts_with(".renderflow-hevc-"),
            "temporary stage survived a handled return");
    }
    Ok(())
}

#[test]
#[ignore = "requires local FFmpeg with libx264, 10-bit libx265, AAC, mov_text and ffprobe"]
fn software_multiple_audio_and_timed_text() -> Result<()> {
    let token = ProcessCancellationToken::new();
    let tools = select_tools(&token)?;
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let input = generate(&root, &tools, Case::Multiple, &token)?;
    let original = local::regular_digest(&input)?;
    let output = root.join("checked output 夢.mp4");
    let checked = encode_file_measured(&input, &output, &original, software(), &token)?;
    let m = &checked.measurements;
    assert_eq!((m.width, m.height, checked.receipt.frames), (320, 240, 48));
    assert_eq!(m.tracks.len(), 4);
    assert_eq!(m.tracks.iter().map(|t| t.output_codec.as_str()).collect::<Vec<_>>(),
        ["hevc", "aac", "aac", "mov_text"]);
    assert!(m.tracks.iter().all(|t| t.packets > 0 &&
        t.max_pts_delta_us <= 1000 && t.max_duration_delta_us <= 1000));
    assert!(m.preserved_tags >= 4);
    assert!(!serde_json::to_string(&checked)?.contains("Fixture title"));
    let observed = inspect::probe(&tools.ffprobe, &output, &token)?;
    assert_eq!(observed.streams[1]["channels"], 2);
    assert_eq!(observed.streams[2]["channels"], 1);
    assert_eq!(observed.streams[2]["tags"]["language"], "fra");
    assert_eq!(local::regular_digest(&output)?, checked.receipt.candidate_sha256);
    assert!(encode_file(&input, &output, &original, software(), &token).is_err());
    assert_eq!(local::regular_digest(&output)?, checked.receipt.candidate_sha256);
    assert_eq!(local::regular_digest(&input)?, original);
    no_stage_left(&root)
}

#[test]
#[ignore = "requires local FFmpeg with libx264, ALAC, libx265 and ffprobe"]
fn rejects_odd_and_incompatible_real_mp4_before_publication() -> Result<()> {
    let token = ProcessCancellationToken::new();
    let tools = select_tools(&token)?;
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    for (case, expected) in [
        (Case::Odd, "expected even bounded geometry"),
        (Case::IncompatibleAudio, "only AAC copy supported"),
    ] {
        let input = generate(&root, &tools, case, &token)?;
        let digest = local::regular_digest(&input)?;
        let output = root.join("must stay absent.mp4");
        let probe = inspect::probe(&tools.ffprobe, &input, &token)?;
        match case {
            Case::Odd => assert_eq!(probe.streams[0]["width"], 321),
            Case::IncompatibleAudio => assert_eq!(probe.streams[1]["codec_name"], "alac"),
            Case::Multiple => unreachable!(),
        }
        let error = encode_file(&input, &output, &digest, software(), &token).unwrap_err();
        assert!(error.to_string().contains(expected), "{error:#}");
        assert!(matches!(output.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound));
        assert_eq!(local::regular_digest(&input)?, digest);
        no_stage_left(&root)?;
    }
    Ok(())
}

#[test]
#[ignore = "interrupts an actual local software encode after its private candidate appears"]
fn interruption_during_candidate_work_keeps_the_source_and_cleans_up() -> Result<()> {
    use std::sync::mpsc::{channel, RecvTimeoutError};
    let token = ProcessCancellationToken::new();
    let tools = select_tools(&token)?;
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let input = generate(&root, &tools, Case::Multiple, &token)?;
    let digest = local::regular_digest(&input)?;
    let output = root.join("interrupted 夢.mp4");
    let (done, stop) = channel::<()>();
    let watch = root.clone();
    let signal = token.clone();
    let worker = std::thread::spawn(move || -> Result<bool> {
        while matches!(stop.recv_timeout(Duration::from_millis(2)), Err(RecvTimeoutError::Timeout)) {
            for entry in fs::read_dir(&watch)? {
                let entry = entry?;
                if entry.file_name().to_string_lossy().starts_with(".renderflow-hevc-")
                    && entry.path().join("candidate.mp4").is_file() {
                    signal.cancel();
                    return Ok(true);
                }
            }
        }
        Ok(false)
    });
    let result = encode_file(&input, &output, &digest, software(), &token);
    drop(done);
    let interrupted = worker.join().expect("candidate monitor completed")?;
    assert!(interrupted && token.is_cancelled(), "missed the cancellation window: {result:?}");
    assert!(result.is_err());
    assert_eq!(local::regular_digest(&input)?, digest);
    assert!(matches!(output.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound));
    no_stage_left(&root)
}
