# Check a disposable HEVC encode

Build the command with `cargo build --locked -p renderflow-cli`. Use a
disposable synthetic MP4 and its canonical absolute path. The command returns
one `renderflow.hevc-candidate-check/v1` JSON report on success. The CLI
rejects an output path and extra encoder arguments. Interruption requests
cancellation using the existing process executor.

~~~sh
renderflow video check-hevc --input "/absolute/clip 夢.mp4" \
  --preset-json '{"id":"hevc-software-quality","version":1}' --format json
~~~

Use `cargo test --locked -p renderflow --lib hevc` for CLI and SDK controls.

For [Flow #192](https://github.com/egohygiene/flow/issues/192), pass one
resolved `steps[i].preset` from a Flow dry run plus a canonical MP4 source.
Use a trusted, local synthetic clip. These examples run a real encode.
Each candidate lives in a temporary directory and is discarded after inspection.

```sh
cargo test --locked -p renderflow --lib video::hevc
cargo run --locked -p renderflow --example check_hevc -- "/absolute/clip 夢.mp4" '{"id":"hevc-software-quality","version":1}'
cargo run --locked -p renderflow --example check_hevc -- "/absolute/clip 夢.mp4" '{"id":"hevc-macos-quality","version":1,"pixel_format":"p010le"}'
```

Use registry-selected FFmpeg and ffprobe. An encoder smoke check runs first.
VideoToolbox requires macOS and a hardware session. Software defaults to CRF 22
(0–51). Hardware defaults to quality 65 (1–100) and requires nv12 or p010le.
A failure stops that preset. Each route needs independent measurements.

The narrow profile admits local, nonfragmented MP4 up to 1 GiB with a single
even, progressive, square-pixel BT.709 limited video, optional AAC and mov_text.
It refuses depth reduction, chapters, attachments, rotation and unsupported
streams. The output must decode, preserve stream order, dispositions, authored
tags and copied packet digests, match timestamps within 1 ms and carry hvc1
with the movie atom before media data. Muxer, vendor and encoder tags can change.

The check requires one packet per decoded video frame, distinct presentation
times at microsecond precision, valid SHA-256 packet digests, and packet
evidence for every stream. Reordered video packets are compared by presentation
time. Copied audio and subtitle packets must retain their order and payloads,
including subtitle packets with identical times. Each mov_text packet needs
a nonnegative duration. Its start, length and end must independently remain
within 1 ms of the input. Missing timing fails closed. Container, video and AAC
durations must agree within 1 ms. Missing AAC rates or channel counts and
changes to reported codec configuration hashes fail this narrow profile.
A valid MP4 outside these constraints can still be refused.

A 16 MiB probe capture or process timeout can exclude long or complex inputs.
The size check and FFmpeg file target are advisory during execution. Use
adequate temporary space. The process network policy records intent.

## Keep a validated local MP4

Only `video encode-hevc` keeps the result. Supply the SHA-256 of the
selected input and an unused canonical absolute MP4 path. Review the
source selection independently before using its digest.

~~~sh
renderflow video encode-hevc --input "/absolute/clip 夢.mp4" \
  --expect-source-sha256 "$SOURCE_SHA256" --output "/absolute/final 夢.mp4" \
  --preset-json '{"id":"hevc-software-quality","version":1,"crf":22}' --format json
~~~

The `renderflow.hevc-export/v1` result binds paths, source and output
hashes, encoder and probe versions and executable hashes, effective preset,
argument digest and validation results. Here `published` means that the
validated MP4 was linked locally. No network distribution is performed.

Both commands use a private input snapshot. Reserve space for it and the
candidate. Use a trusted PATH with absolute directories and an output
folder without concurrent writers. Tool hashes are rechecked before
publication. These observations cannot prevent changes between reads.
Export requires hard-link support. Cancellation observed before the link
leaves the destination unused. The link commits the file. A subsequent
readback or cleanup failure may leave a complete output. Preserve it for
inspection and select another name before retrying. Forced termination
can also leave temporary files. The checks confer no host qualification.
