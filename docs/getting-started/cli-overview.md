# CLI Overview

Renderflow exposes a small top-level CLI with focused subcommands.

## Top-level commands

| Command | Purpose |
|---|---|
| `renderflow build` | Standard build pipeline; can also switch into graph mode with `--target` or `--all` |
| `renderflow watch` | Watch config/input/templates and rebuild on change |
| `renderflow audit` | Write an optimization audit report to `audits/` |
| `renderflow inspect` | Visualize a DAG as a tree or Graphviz DOT |
| `renderflow plugin ...` | Inspect plugin registry state |
| `renderflow ai ...` | Inspect AI providers, models, diagnostics, and cache |
| `renderflow graph ...` | Inspect, explain, export, and analyze execution plans |

## Global flags

- `--verbose` enables DEBUG logging
- `--debug` enables TRACE logging

Logging uses human-formatted stderr with INFO as the default. If both flags are
set, `--debug` takes precedence. These flags configure the subscriber only when
the CLI successfully installs it.

An embedding application's existing global tracing subscriber and its filtering
remain in control. Repeated CLI logging initialization continues without panic
or an extra diagnostic. The existing `app::init_logging(&Cli)` helper is
best-effort and retains its unit return type; it does not report every
initialization failure or roll back a partially installed tracing/log bridge.
The library's `app::run_cli` dispatcher does not initialize logging itself.

## Shorthand mode

Passing a config path without a subcommand is equivalent to `renderflow build --config ...`.

```bash
renderflow my-project.yaml
```

## Build modes

### Standard build

Uses `outputs:` from `renderflow.yaml` and runs the built-in transform + render pipeline.

### Graph build

`renderflow build --target pdf` or `renderflow build --all` resolves reachable
formats through the built-in capability registry. A `transforms` YAML file is
optional and adds project-specific edges to that graph.

Planning keeps provider availability explicit. A dry run can retain a
policy-allowed branch as `unavailable` so it remains inspectable; execution
still fails preflight before running a transform when a required provider is
missing.

## Inspection commands

- `inspect` is a lightweight DAG visualizer
- `graph plan` renders the canonical execution plan
- `graph explain` prints planner diagnostics
- `graph stats` prints metadata such as nodes, edges, depth, waves, and estimated cost/quality

Continue with the [CLI reference](../cli-reference/index.md) for flags and examples.

## Optional document experiment

`renderflow docling evaluate --request FILE --output-dir NEW_DIRECTORY` runs an
explicitly enabled, unqualified synthetic-PDF experiment with pre-provisioned
Docling and model pins. It installs nothing and does not alter build defaults.
See [the evaluation guide](../user-guide/docling-evaluation.md) for its request,
bounds, evidence and deferred native qualification.
