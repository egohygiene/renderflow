//! Standalone disposable encode from an explicit preset and local MP4.
use anyhow::{ensure, Context, Result};
use renderflow::process::ProcessCancellationToken;
use renderflow::video::hevc::{check_candidate, Preset};

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let source = args.next().context("expected an absolute source path")?;
    let raw = args.next().context("expected preset JSON")?;
    ensure!(args.next().is_none() && raw.len() <= 1024, "one bounded preset required");
    let preset: Preset = serde_json::from_str(raw.to_str().context("expected UTF-8 preset")?)?;
    let token = ProcessCancellationToken::new();
    let signal = token.clone();
    ctrlc::set_handler(move || signal.cancel())?;
    let report = check_candidate(std::path::Path::new(&source), preset, &token)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
