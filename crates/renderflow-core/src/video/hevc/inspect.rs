use super::{path_text, run, strings, Preset, ProcessCancellationToken};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io::{Read, Seek, SeekFrom}, path::Path};

pub(super) fn container(path: &Path, faststart: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    ensure!(meta.is_file() && (16..=1_073_741_824).contains(&meta.len()), "expected regular MP4 up to 1 GiB");
    let mut file = fs::File::open(path)?;
    let mut pos = 0_u64;
    let mut movie = None;
    let mut data = None;
    for _ in 0..4096 {
        if pos == meta.len() { break; }
        file.seek(SeekFrom::Start(pos))?;
        let mut header = [0; 8];
        file.read_exact(&mut header)?;
        let short = u32::from_be_bytes(header[..4].try_into()?);
        let kind = &header[4..];
        ensure!(pos > 0 || kind == b"ftyp", "missing initial file type atom");
        let length = match short {
            0 => meta.len() - pos,
            1 => {
                let mut extended = [0; 8];
                file.read_exact(&mut extended)?;
                let large = u64::from_be_bytes(extended);
                ensure!(large >= 16, "invalid extended atom");
                large
            }
            _ => u64::from(short),
        };
        ensure!(length >= 8 && length <= meta.len() - pos, "invalid top-level atom");
        match kind {
            b"moov" => ensure!(movie.replace(pos).is_none(), "multiple movie atoms"),
            b"mdat" => { data.get_or_insert(pos); }
            b"moof" => bail!("fragmented MP4 is outside this profile"),
            _ => {}
        }
        pos += length;
    }
    ensure!(pos == meta.len() && movie.is_some() && data.is_some(), "incomplete MP4");
    ensure!(!faststart || movie < data, "movie atom must precede media data");
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct Probe {
    pub streams: Vec<Value>,
    chapters: Vec<Value>,
    format: Value,
    packets: Vec<Packet>,
}

#[derive(Deserialize)]
struct Packet {
    stream_index: usize,
    pts_time: String,
    duration_time: Option<String>,
    data_hash: String,
}

pub(super) fn probe(tool: &str, file: &Path, token: &ProcessCancellationToken) -> Result<Probe> {
    probe_bounded(tool, file, token, 900)
}

pub(super) fn probe_bounded(
    tool: &str, file: &Path, token: &ProcessCancellationToken, seconds: u64,
) -> Result<Probe> {
    let args = strings(&[
        "-v", "error", "-protocol_whitelist", "file", "-f", "mov",
        "-show_streams", "-show_chapters", "-show_format", "-count_frames",
        "-show_packets", "-show_data_hash", "sha256", "-show_entries",
        "packet=stream_index,pts_time,duration_time,data_hash:stream:stream_tags:stream_disposition:stream_side_data:chapter:format:format_tags",
        "-of", "json", "-i", path_text(file)?,
    ]);
    Ok(serde_json::from_slice(&run(tool, args, token, seconds)?)?)
}

fn number(text: &Value) -> Result<u64> {
    Ok(text.as_str().context("missing decoded frame count")?.parse()?)
}

fn seconds(text: &str) -> Result<f64> {
    let value: f64 = text.parse()?;
    ensure!(value.is_finite() && value.abs() <= 3600.0, "unbounded time");
    Ok(value)
}

fn valid_hash(value: &str) -> bool {
    value.strip_prefix("SHA256:").is_some_and(|hex| {
        hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

fn positive_duration(item: &Value) -> Result<f64> {
    let value = seconds(item["duration"].as_str().context("missing duration")?)?;
    ensure!(value > 0.0, "invalid duration");
    Ok(value)
}

pub(super) fn admit(report: &Probe, preset: Preset, candidate: bool) -> Result<()> {
    ensure!(report.chapters.is_empty() && (1..=16).contains(&report.streams.len()), "unsupported chapters or stream count");
    ensure!(report.format["format_name"].as_str().is_some_and(|s| s.split(',').any(|x| x == "mp4")), "expected MP4");
    positive_duration(&report.format)?;
    for item in std::iter::once(&report.format).chain(&report.streams) {
        if let Some(tags) = item.get("tags") {
            ensure!(tags.as_object().is_some_and(|map| map.values().all(Value::is_string)),
                "malformed metadata evidence");
        }
    }
    let mut packet_counts = vec![0_u64; report.streams.len()];
    for packet in &report.packets {
        ensure!(valid_hash(&packet.data_hash), "invalid packet digest");
        seconds(&packet.pts_time)?;
        *packet_counts.get_mut(packet.stream_index).context("unknown packet stream")? += 1;
        if report.streams[packet.stream_index]["codec_type"] == "subtitle" {
            subtitle_duration(packet)?;
        }
    }
    let mut videos = 0;
    for (index, stream) in report.streams.iter().enumerate() {
        ensure!(stream["index"].as_u64() == Some(index as u64), "non-contiguous stream indices");
        ensure!(stream["disposition"]["attached_pic"] == 0, "artwork is unsupported");
        ensure!(packet_counts[index] > 0, "missing stream packets");
        if let Some(hash) = stream.get("extradata_hash") {
            ensure!(hash.as_str().is_some_and(valid_hash), "invalid codec configuration digest");
        }
        match stream["codec_type"].as_str() {
            Some("video") => {
                videos += 1;
                let w = stream["width"].as_u64().context("missing width")?;
                let h = stream["height"].as_u64().context("missing height")?;
                ensure!((2..=8192).contains(&w) && (2..=8192).contains(&h)
                    && w % 2 == 0 && h % 2 == 0, "expected even bounded geometry");
                ensure!(stream["sample_aspect_ratio"] == "1:1" && stream["field_order"] == "progressive"
                    && stream["color_space"] == "bt709" && stream["color_transfer"] == "bt709"
                    && stream["color_primaries"] == "bt709" && stream["color_range"] == "tv"
                    && stream["tags"]["rotate"].is_null()
                    && stream.get("side_data_list").is_none_or(|list| list.as_array().is_some_and(Vec::is_empty)),
                    "unsupported color, rotation, interlace or side data");
                positive_duration(stream)?;
                ensure!(number(&stream["nb_read_frames"])? == packet_counts[index],
                    "expected one presentation timestamp per decoded video frame");
                if candidate {
                    ensure!(stream["codec_name"] == "hevc" && stream["codec_tag_string"] == "hvc1"
                        && stream["pix_fmt"] == preset.output_format(), "unexpected HEVC representation");
                } else {
                    ensure!(matches!(stream["codec_name"].as_str(), Some("hevc" | "h264"))
                        && (stream["pix_fmt"] == "yuv420p" || (stream["pix_fmt"] == "yuv420p10le"
                        && preset.output_format() == "yuv420p10le")), "unsupported source codec or depth loss");
                }
            }
            Some("audio") => {
                ensure!(stream["codec_name"] == "aac", "only AAC copy supported");
                ensure!(stream["channels"].as_u64().is_some_and(|c| c > 0)
                    && stream["sample_rate"].as_str().and_then(|s| s.parse::<u32>().ok()).is_some_and(|r| r > 0),
                    "missing AAC channel or rate evidence");
                positive_duration(stream)?;
            }
            Some("subtitle") => ensure!(stream["codec_name"] == "mov_text", "only mov_text copy supported"),
            _ => bail!("unmapped stream class"),
        }
    }
    ensure!(videos == 1, "one video required");
    Ok(())
}

fn subtitle_duration(packet: &Packet) -> Result<u64> {
    let duration = seconds(packet.duration_time.as_deref().context("missing subtitle duration")?)?;
    ensure!(duration >= 0.0, "negative subtitle duration");
    Ok((duration * 1_000_000.0).round() as u64)
}

fn duration_us(value: &Value) -> Result<u64> {
    let us = (positive_duration(value)? * 1_000_000.0).round() as u64;
    ensure!(us > 0, "sub-microsecond duration");
    Ok(us)
}

fn tags(before: &Value, after: &Value) -> Result<usize> {
    let mut retained = 0;
    if let Some(tags) = before["tags"].as_object() {
        for (name, value) in tags {
            if !matches!(name.as_str(), "encoder" | "major_brand" | "minor_version" | "compatible_brands" | "vendor_id") {
                ensure!(after["tags"].get(name.as_str()) == Some(value), "source tag changed: {name}");
                retained += 1;
            }
        }
    }
    Ok(retained)
}

#[derive(Debug, Serialize)]
pub struct Track {
    pub source_codec: String,
    pub output_codec: String,
    pub packets: usize,
    pub max_pts_delta_us: u64,
    pub max_duration_delta_us: u64,
}

#[derive(Debug, Serialize)]
pub struct Measurements {
    pub width: u64,
    pub height: u64,
    pub source_pixel_format: String,
    pub sample_aspect_ratio: String,
    pub field_order: String,
    pub color_space: String,
    pub color_transfer: String,
    pub color_primaries: String,
    pub color_range: String,
    pub source_duration_us: u64,
    pub output_duration_us: u64,
    pub preserved_tags: usize,
    pub tracks: Vec<Track>,
}

#[cfg(test)]
pub(super) fn compare(before: &Probe, after: &Probe) -> Result<u64> {
    Ok(measure(before, after)?.0)
}

// Call after both probes pass admission. Keep ordered measurements and tag
// counts, never copy private metadata values or packet contents into receipts.
pub(super) fn measure(before: &Probe, after: &Probe) -> Result<(u64, Measurements)> {
    ensure!(before.streams.len() == after.streams.len(), "stream count changed");
    let source_duration_us = duration_us(&before.format)?;
    let output_duration_us = duration_us(&after.format)?;
    ensure!(source_duration_us.abs_diff(output_duration_us) <= 1000, "container duration changed");
    let mut preserved_tags = tags(&before.format, &after.format)?;
    let mut tracks = Vec::new();
    let mut frames = 0;
    for (index, (source, encoded)) in before.streams.iter().zip(&after.streams).enumerate() {
        ensure!(source["codec_type"] == encoded["codec_type"] && source["disposition"] == encoded["disposition"],
            "stream order or disposition changed");
        preserved_tags += tags(source, encoded)?;
        let video = source["codec_type"] == "video";
        if video {
            frames = number(&source["nb_read_frames"])?;
            ensure!(number(&encoded["nb_read_frames"])? == frames && source["width"] == encoded["width"]
                && source["height"] == encoded["height"], "frame count or geometry changed");
        }
        let subtitle = source["codec_type"] == "subtitle";
        let mut max_duration_delta_us = 0;
        if !subtitle || source.get("duration").is_some() || encoded.get("duration").is_some() {
            max_duration_delta_us = duration_us(source)?.abs_diff(duration_us(encoded)?);
            ensure!(max_duration_delta_us <= 1000, "stream duration changed");
        }
        if !video {
            for field in ["codec_name", "codec_tag_string", "profile", "channels", "sample_rate",
                          "channel_layout", "extradata_hash"] {
                ensure!(source[field] == encoded[field], "copied stream parameters changed");
            }
        }
        // Only video permits encoder reordering. Preserve the original packet order of
        // copied streams, including the order of subtitle packets sharing a timestamp.
        let timeline = |p: &Probe| -> Result<Vec<(i64, String, u64)>> {
            let mut points = Vec::new();
            for packet in p.packets.iter().filter(|packet| packet.stream_index == index) {
                let micros = (seconds(&packet.pts_time)? * 1_000_000.0).round() as i64;
                let duration = if subtitle { subtitle_duration(packet)? } else { 0 };
                points.push((micros, if video { String::new() } else { packet.data_hash.clone() }, duration));
            }
            if video {
                points.sort_unstable_by_key(|point| point.0);
            }
            ensure!(points.windows(2).all(|pair| {
                pair[0].0 < pair[1].0 || (source["codec_type"] == "subtitle" && pair[0].0 == pair[1].0)
            }), "ambiguous video clock or reordered copied packets");
            Ok(points)
        };
        let left = timeline(before)?;
        let right = timeline(after)?;
        ensure!(!left.is_empty() && left.len() == right.len(), "packet count changed");
        let mut max_pts_delta_us = 0;
        for ((t, a, duration), (u, b, next_duration)) in left.iter().zip(&right) {
            max_pts_delta_us = max_pts_delta_us.max(t.abs_diff(*u));
            max_duration_delta_us = max_duration_delta_us.max(duration.abs_diff(*next_duration));
            ensure!(max_pts_delta_us <= 1000 && max_duration_delta_us <= 1000 && a == b,
                "timestamps, subtitle duration or copied packet bytes changed");
            if subtitle {
                let end = *t + i64::try_from(*duration)?;
                let next_end = *u + i64::try_from(*next_duration)?;
                ensure!(end.abs_diff(next_end) <= 1000, "subtitle end changed");
            }
        }
        tracks.push(Track {
            source_codec:source["codec_name"].as_str().context("missing input codec")?.to_owned(),
            output_codec:encoded["codec_name"].as_str().context("missing output codec")?.to_owned(),
            packets:left.len(), max_pts_delta_us, max_duration_delta_us,
        });
    }
    let video = before.streams.iter().find(|s| s["codec_type"] == "video").context("missing video")?;
    let field = |key: &str| -> Result<String> {
        Ok(video[key].as_str().context("missing admitted video field")?.to_owned())
    };
    Ok((frames, Measurements {
        width:video["width"].as_u64().context("missing width")?,
        height:video["height"].as_u64().context("missing height")?,
        source_pixel_format:field("pix_fmt")?,
        sample_aspect_ratio:field("sample_aspect_ratio")?, field_order:field("field_order")?,
        color_space:field("color_space")?, color_transfer:field("color_transfer")?,
        color_primaries:field("color_primaries")?, color_range:field("color_range")?,
        source_duration_us, output_duration_us, preserved_tags, tracks,
    }))
}
