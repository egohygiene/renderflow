# Compare and share Studio routes

Run from this repository with a local Rust toolchain.

```sh
cargo test --locked -p renderflow --lib graph::studio
cargo run --locked -q -p renderflow --example studio_routes
```

The synthetic example compares a WAV mix and an AIFF alternative. Both can
reach MP3. The WAV path via FLAC wins on modeled fidelity despite its extra
hop. MP3 and Opus should count four independent steps, three unique steps
and one avoided conversion. The reversible FLAC edge cannot revisit WAV.
The loss and cost numbers are graph inputs, not audio measurements.

Use `TransformGraph::studio_routes` on the graph filtered to the reviewed
providers. Treat all candidate originals as equivalent masters or narrow
the source list first. Input IDs are local keys. A source identity is a
zero-step route. A missing route stays in `unreachable`. A search limit
or an unsafe merge rejects the report. Each group's order references the
same edge identities as its routes and never merges across originals.
The report includes provider evidence. Review it locally before sharing.
It conveys no permission to execute, write or publish.
