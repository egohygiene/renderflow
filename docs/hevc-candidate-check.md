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
including subtitle packets with identical times. Container, video and AAC
durations must agree within 1 ms. Missing AAC rates or channel counts and
changes to reported codec configuration hashes fail this narrow profile.
A valid MP4 outside these constraints can still be refused.

A 16 MiB probe capture or process timeout can exclude long or complex inputs.
The size check and FFmpeg file target are advisory during execution. Use
adequate temporary space. The process network policy records intent.

This SDK check returns diagnostic evidence only. A stable binding still needs
real Mac/software tests, source and executable pins throughout execution,
destination collision checks, atomic publication, cancellation recovery and
accepted artifact receipts. The HandBrake CLI and Flow approval path are unchanged.
