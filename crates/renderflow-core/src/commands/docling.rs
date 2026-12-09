use anyhow::{ensure, Context, Result};
use std::path::Path;
use crate::cli::DoclingCommands;
use crate::docling::EvaluationRequest;
use crate::process::ProcessCancellationToken;
use crate::publication::local;

pub fn run(command: DoclingCommands) -> Result<()> {
    match command {
        DoclingCommands::Evaluate { request, output_dir } => {
            let bytes = local::read_file(Path::new(&request), 64 * 1024)?;
            let selected = EvaluationRequest::from_json(&bytes)?;
            let token = ProcessCancellationToken::new();
            let handler_token = token.clone();
            ctrlc::set_handler(move || handler_token.cancel()).context("docling.cancel_handler")?;
            let report = crate::docling::evaluate(&selected, Path::new(&output_dir), token)?;
            let observed = report.status == "observed_unqualified";
            println!("{}", serde_json::to_string_pretty(&report)?);
            ensure!(observed, "docling.evaluation: retained failure evidence; provider/output did not pass the selected profile");
        }
    }
    Ok(())
}
