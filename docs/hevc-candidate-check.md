# Check a disposable HEVC encode

## Test one encoder without a source

Run these commands from a trusted checkout with the selected FFmpeg and
ffprobe on an absolute PATH. The diagnostic uses a temporary MP4 only.

~~~sh
cargo build --locked --package renderflow-cli --bin renderflow
./target/debug/renderflow video probe-hevc --preset-json '{"id":"hevc-software-quality","version":1}' --format json
./target/debug/renderflow video probe-hevc --preset-json '{"id":"hevc-macos-quality","version":1,"pixel_format":"p010le"}' --format json
~~~

Read `status` in `renderflow.hevc-readiness/v1`. A completed diagnostic can
report `unavailable`. The reason identifies an unsupported host, missing
tools, unavailable encoder or pixel format, failed initialization, failed
sample validation or changed tools. Cancellation and cleanup errors fail
the command. No route changes the requested encoder. Test `nv12` separately.

A ready response requires the encoder help to advertise the exact input
pixel format, two generated frames encoded with the requested controls,
and a checked, decoded hvc1 MP4. The toolchain hashes and host identify
this trial. A 320×240 sample can fail on a host that supports other sizes.
This tests initialization on this sample. It cannot measure perceptual
quality, promise support for a particular master or qualify a release.

## Check a selected input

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

## Retain measurements

Add `--receipt-version 2` to `video encode-hevc` for
`renderflow.hevc-export/v2`, or call `encode_file_measured` through
the SDK. The default stays v1. Both versions perform a single encode,
verification and exclusive link. Neither upgrades or replaces a file.
Select the version before approving the job.

Version 2 adds the host OS and architecture, encoder, input format,
fallback policy and measured comparison. The measurements retain the
source representation and admitted geometry and color, both container
durations in microseconds, preserved tag count, and a track per stream
in source order. Each track records codecs, packet count, maximum
presentation-time difference and maximum checked duration difference.
Subtitle start, length and end must all pass. Tag values and packet
contents are excluded. Keep paths and tool identities private.

### Staging and interruption

Each operation owns one private `.renderflow-hevc-*` directory. Exports
stage beside the destination to support exclusive hard-link publication.
The source snapshot uses bounded chunks and observes cancellation between
reads. On handled failures, including a cancelled encoder, the provider
explicitly closes the stage and reports cleanup errors. It never searches for
or removes a sibling directory. The final link remains the commit point.

An abrupt kill, host shutdown or I/O failure can leave private staging files.
Inspect the chosen destination before retrying. If publication already
happened, keep the file for reconciliation. No cancellation result authorizes
deletion or replacement of that file.

### Supervised CLI cancellation

Standalone use keeps the existing Ctrl-C handler. A process supervisor can
set `RENDERFLOW_HEVC_PARENT_PIPE=1` for the HEVC CLI child only and give it
an empty, private stdin pipe. Keep the write end open until the child has
exited. Closing the last writer requests cancellation through the same
token as Ctrl-C, even when the child inherits a blocked signal mask. Any
input byte or read error also requests cancellation. No media, control
commands or credentials travel over the pipe. A terminal is rejected.

The supervisor should wait for cooperative cleanup before forced termination.
The child can already have published when cancellation arrives. Inspect the
result as described above. Library callers keep supplying their own token.

## Disposable native software checks

Run these from the Renderflow checkout with trusted FFmpeg and ffprobe on
PATH. They need lavfi, libx264, a 10-bit libx265 build, AAC, ALAC, SRT and
mov_text. Each test generates its own two-second sources in a new private
temporary directory. No original video, network service or GPU is required.

```sh
cargo test --locked --package renderflow --lib video::hevc::native -- --ignored --test-threads=1
```

The first case checks preservation of two different AAC tracks, timed text
and metadata, then attempts to reuse the occupied output. The rejection
cases inspect the generated source and require a specific refusal for
321×241 video or ALAC in MP4. The interruption case cancels after observing
the private candidate. A missed cancellation window fails that check.
All three inspect source identity, destination state and staging cleanup.
These opt-in tests are separate from Mac hardware evidence and from
the default unit tests.
