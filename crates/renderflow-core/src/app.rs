use anyhow::{bail, Result};
use clap::Parser;
use tracing::info;

use crate::cli::{
    AiCommands, AiSkillCommands, BriefingCommands, BundleCommands, Cli, Commands,
    CompositionCommands, DnaCommands, DoctorProfile, DoctorReportFormat, EbookCommands,
    FontCommands, GraphCommands, LuluCommands, LyricsCommands, PluginCommands,
    PresentationCommands, PublicationCommands, ScreenplayCommands, SpecCommands, SpeechCommands,
    SubtitleCommands, ToolCommands, VideoCommands,
};
use crate::video::HandBrakeLimits;
use crate::{commands, transforms};

/// Attempt the existing stderr logging setup for a renderflow CLI run.
///
/// An embedding application may already own the global tracing subscriber.
/// Registration refusal is deliberately non-fatal: keep that subscriber and
/// continue without an extra diagnostic or a change to command-result output.
/// This compatibility function retains its original unit return type. It does
/// not promise rollback of partial tracing/log-bridge initialization.
pub fn init_logging(cli: &Cli) {
    let log_level = if cli.debug {
        tracing::Level::TRACE
    } else if cli.verbose {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };

    let _ = tracing_subscriber::fmt()
        .with_max_level(log_level)
        .with_writer(std::io::stderr)
        .try_init();
}

/// Dispatch a parsed CLI command.
pub fn run_cli(cli: Cli) -> Result<()> {
    match cli.command {
        Some(Commands::Docling { command }) => commands::docling::run(command)?,
        Some(Commands::Diagnostics { command }) => commands::diagnostics::run(command)?,
        Some(Commands::ReleaseContract) => println!(
            "{}",
            serde_json::to_string_pretty(&crate::release_contract::describe()?)?
        ),
        Some(Commands::PublicationStatus {
            manifest,
            manifest_sha256,
            output_root,
        }) => {
            let report = crate::release_contract::publication_status(
                std::path::Path::new(&manifest),
                &manifest_sha256,
                std::path::Path::new(&output_root),
            )?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Some(Commands::Build {
            config,
            dry_run,
            resume,
            optimization,
            target,
            profile,
            exclude,
            all,
        }) => {
            let target_override = if let Some(target) = target.as_deref() {
                commands::build::BuildTargetOverride::Target(target)
            } else if let Some(profile) = profile.as_deref() {
                commands::build::BuildTargetOverride::Profile(profile)
            } else if all {
                commands::build::BuildTargetOverride::AllReachable
            } else {
                commands::build::BuildTargetOverride::Configured
            };
            commands::build::run_selection(commands::build::BuildOptions {
                config_path: &config,
                dry_run,
                resume,
                optimization,
                target_override,
                exclude: &exclude,
            })?;
        }
        Some(Commands::Watch { config, debounce }) => commands::watch::run(&config, debounce)?,
        Some(Commands::Audit) => commands::audit::run()?,
        Some(Commands::Inspect {
            input,
            config,
            output_format,
            target,
            all,
            export,
            media_type,
            extract,
            recursive,
            store,
            max_depth,
            max_artifacts,
            max_extracted_bytes,
            max_expansion_ratio,
        }) => {
            if let Some(input) = input {
                commands::inspect::run_artifact(
                    &input,
                    media_type.as_deref(),
                    extract,
                    recursive,
                    &store,
                    crate::intake::IntakeBudgets {
                        max_depth,
                        max_artifacts,
                        max_extracted_bytes,
                        max_expansion_ratio,
                    },
                    export.as_deref(),
                )?;
            } else {
                commands::inspect::run(
                    &config,
                    &output_format,
                    target.as_deref(),
                    all,
                    export.as_deref(),
                    None,
                )?;
            }
        }
        Some(Commands::Plugin {
            subcommand,
            transforms: registry_path,
            format,
        }) => {
            if let Some(path) = registry_path {
                commands::plugin::run_configured(&subcommand, &path, &format)?;
            } else {
                anyhow::ensure!(
                    format == "text",
                    "plugin --format json requires --transforms FILE"
                );
                let registry = transforms::plugin::PluginRegistry::new();
                match subcommand {
                    PluginCommands::List => commands::plugin::run_list(&registry)?,
                    PluginCommands::Info { name } => commands::plugin::run_info(&registry, &name)?,
                    PluginCommands::Validate => commands::plugin::run_validate(&registry)?,
                    PluginCommands::Doctor => commands::plugin::run_doctor(&registry)?,
                }
            }
        }
        Some(Commands::Ai { subcommand }) => match subcommand {
            AiCommands::Summary { subcommand } => commands::summary::run(subcommand)?,
            AiCommands::Profile {
                profile,
                catalog,
                skill,
                format,
            } => commands::ai::run_profile(&profile, catalog.as_deref(), &skill, &format)?,
            AiCommands::Matrix { format, catalog } => {
                commands::ai::run_matrix(&format, catalog.as_deref())?
            }
            AiCommands::Resolve {
                skill,
                skill_version,
                execution_preference,
                allow_remote,
                allow_unverified,
                format,
                catalog,
            } => commands::ai::run_resolve(
                &skill,
                skill_version.as_deref(),
                &execution_preference,
                allow_remote,
                allow_unverified,
                &format,
                catalog.as_deref(),
            )?,
            AiCommands::Skills { subcommand } => match subcommand {
                AiSkillCommands::List { format } => commands::ai::run_skills_list(&format)?,
                AiSkillCommands::Inspect {
                    id,
                    version,
                    format,
                } => commands::ai::run_skills_inspect(&id, version.as_deref(), &format)?,
                AiSkillCommands::Validate { path, format } => {
                    commands::ai::run_skills_validate(path.as_deref(), &format)?
                }
            },
            AiCommands::Providers => commands::ai::run_providers()?,
            AiCommands::Models => commands::ai::run_models()?,
            AiCommands::Doctor { ollama_endpoint } => commands::ai::run_doctor(&ollama_endpoint)?,
            AiCommands::Cache { path } => commands::ai::run_cache(&path)?,
        },
        Some(Commands::Dna { subcommand }) => match subcommand {
            DnaCommands::Sonic { subcommand } => commands::sonic::run(subcommand)?,
            DnaCommands::Extract {
                input,
                output,
                store,
                media_type,
                format,
                max_source_bytes,
                max_observations,
                allow_ai,
                allow_network,
                allow_remote,
                protected_reference,
            } => commands::dna::run_extract(
                &input,
                output.as_deref(),
                &store,
                media_type.as_deref(),
                &format,
                max_source_bytes,
                max_observations,
                allow_ai,
                allow_network,
                allow_remote,
                &protected_reference,
            )?,
            DnaCommands::Validate { input, format } => {
                commands::dna::run_validate(&input, &format)?
            }
            DnaCommands::Compare {
                left,
                right,
                output,
                format,
            } => commands::dna::run_compare(&left, &right, output.as_deref(), &format)?,
        },
        Some(Commands::Font { subcommand }) => match subcommand {
            FontCommands::Validate { registry, format } => {
                commands::font::run_validate(&registry, &format)?
            }
            FontCommands::Resolve {
                registry,
                target,
                output,
                format,
            } => commands::font::run_resolve(&registry, &target, output.as_deref(), &format)?,
            FontCommands::Css { registry, output } => {
                commands::font::run_css(&registry, output.as_deref())?
            }
        },
        Some(Commands::Svg { subcommand }) => commands::svg::run(subcommand)?,
        Some(Commands::Composition { subcommand }) => match subcommand {
            CompositionCommands::Inspect { input } => commands::composition::run_inspect(&input)?,
            CompositionCommands::Plan(arguments) => commands::composition::run_plan(arguments)?,
            CompositionCommands::Render(arguments) => commands::composition::run_render(arguments)?,
        },
        Some(Commands::Graph { subcommand }) => match subcommand {
            GraphCommands::Plan {
                config,
                format,
                target,
                profile,
                exclude,
                export,
                optimization,
            } => commands::graph::run_plan(
                &config,
                &format,
                target.as_deref(),
                profile.as_deref(),
                &exclude,
                export.as_deref(),
                optimization,
            )?,
            GraphCommands::Render {
                config,
                format,
                target,
                export,
                optimization,
            } => commands::graph::run_render(
                &config,
                &format,
                target.as_deref(),
                export.as_deref(),
                optimization,
            )?,
            GraphCommands::Explain {
                config,
                target,
                optimization,
            } => commands::graph::run_explain(&config, target.as_deref(), optimization)?,
            GraphCommands::Export {
                config,
                format,
                output,
                target,
                optimization,
            } => commands::graph::run_export(
                &config,
                &format,
                &output,
                target.as_deref(),
                optimization,
            )?,
            GraphCommands::Doctor {
                config,
                target,
                optimization,
            } => commands::graph::run_doctor(&config, target.as_deref(), optimization)?,
            GraphCommands::Stats {
                config,
                target,
                optimization,
            } => commands::graph::run_stats(&config, target.as_deref(), optimization)?,
        },
        Some(Commands::Tools { subcommand }) => match subcommand {
            ToolCommands::Ecosystem {
                format,
                capability,
                preferred,
                available_only,
            } => commands::tools::run_ecosystem(
                &format,
                capability.as_deref(),
                &preferred,
                available_only,
            )?,
            ToolCommands::List { format, transforms } => {
                commands::tools::run_list(transforms.as_deref(), &format)?
            }
            ToolCommands::Inspect {
                id,
                format,
                transforms,
            } => commands::tools::run_inspect(&id, transforms.as_deref(), &format)?,
            ToolCommands::Variants {
                id,
                models_dir,
                format,
            } => commands::tools::run_variants(&id, models_dir.as_deref(), &format)?,
        },
        Some(Commands::Ebook { subcommand }) => match subcommand {
            EbookCommands::Inspect {
                input,
                format,
                epubcheck,
                fixed_layout,
                run_manifest,
            } => commands::ebook::run_inspect(
                &input,
                &format,
                epubcheck,
                fixed_layout,
                run_manifest.as_deref(),
            )?,
            EbookCommands::Capabilities { format } => commands::ebook::run_capabilities(&format)?,
        },
        Some(Commands::Publication { subcommand }) => match subcommand {
            PublicationCommands::ColoringBookPreflight {
                contract,
                output,
                format,
                allow_remote,
            } => commands::publication::run_coloring_book_preflight(
                &contract,
                output.as_deref(),
                &format,
                allow_remote,
            )?,
            PublicationCommands::MagazineCandidates {
                config,
                asset_role,
                output,
                format,
                ai,
                ai_catalog,
                ai_preference,
                allow_remote,
                allow_unverified,
                source_approved_for_ai,
                privacy_approved_for_remote,
                openai_endpoint,
                openai_api_key_env,
            } => commands::publication::run_magazine_candidates(
                &config,
                &asset_role,
                output.as_deref(),
                &format,
                ai,
                ai_catalog.as_deref(),
                &ai_preference,
                allow_remote,
                allow_unverified,
                source_approved_for_ai,
                privacy_approved_for_remote,
                openai_endpoint.as_deref(),
                &openai_api_key_env,
            )?,
            PublicationCommands::Lulu { subcommand } => match subcommand {
                LuluCommands::Rules { format, output } => {
                    commands::publication::run_lulu_rules(&format, output.as_deref())?
                }
                LuluCommands::Preflight {
                    request,
                    format,
                    output,
                    epubcheck,
                } => commands::publication::run_lulu_preflight(
                    &request,
                    &format,
                    output.as_deref(),
                    epubcheck,
                )?,
            },
        },
        Some(Commands::Screenplay { subcommand }) => match subcommand {
            ScreenplayCommands::Inspect { input, format } => {
                commands::screenplay::run_inspect(&input, &format)?
            }
            ScreenplayCommands::Convert(arguments) => commands::screenplay::run_convert(arguments)?,
            ScreenplayCommands::Recover(arguments) => {
                commands::screenplay_recovery::run_recover(arguments)?
            }
            ScreenplayCommands::Analyze { input } => commands::screenplay_pdf::run_analyze(&input)?,
            ScreenplayCommands::Pdf(arguments) => commands::screenplay_pdf::run_pdf(arguments)?,
            ScreenplayCommands::PackageFingerprint { package_root } => {
                commands::screenplay_pdf::run_package_fingerprint(&package_root)?
            }
        },
        Some(Commands::Speech { subcommand }) => match subcommand {
            SpeechCommands::Inspect(arguments) => commands::speech::run_inspect(arguments)?,
            SpeechCommands::Transcribe(arguments) => commands::speech::run_transcribe(*arguments)?,
            SpeechCommands::Timeline(arguments) => commands::speech::run_timeline(arguments)?,
            SpeechCommands::Align(arguments) => commands::speech::run_align(arguments)?,
        },
        Some(Commands::Bundle { subcommand }) => match subcommand {
            BundleCommands::Verify(arguments) => commands::bundle::verify(arguments)?,
            BundleCommands::Export(arguments) => commands::bundle::export(arguments)?,
            BundleCommands::VerifyPortable(arguments) => {
                commands::bundle::verify_portable(arguments)?
            }
        },
        Some(Commands::Briefing { subcommand }) => match subcommand {
            BriefingCommands::Plan { input } => commands::briefing::plan(&input)?,
            BriefingCommands::Build(arguments) => commands::briefing::build(arguments)?,
        },
        Some(Commands::Presentation { subcommand }) => match subcommand {
            PresentationCommands::Fingerprint { installation_root } => {
                commands::presentation::fingerprint(&installation_root)?
            }
            PresentationCommands::Inspect { input } => commands::presentation::inspect(&input)?,
            PresentationCommands::Plan(arguments) => commands::presentation::run(arguments, false)?,
            PresentationCommands::Build(arguments) => commands::presentation::run(arguments, true)?,
        },
        Some(Commands::Lyrics { subcommand }) => match subcommand {
            LyricsCommands::Inspect {
                input,
                input_format,
                language,
                revision,
                reviewed,
            } => commands::lyrics::inspect(
                &input,
                input_format.as_deref(),
                language,
                revision,
                reviewed,
            )?,
        },
        Some(Commands::Subtitles { subcommand }) => match subcommand {
            SubtitleCommands::Inspect { input } => commands::subtitles::run_inspect(&input)?,
            SubtitleCommands::Convert {
                input,
                input_format,
                output,
                output_format,
            } => commands::subtitles::run_convert(&input, &input_format, &output, &output_format)?,
            SubtitleCommands::Extract {
                input,
                stream_index,
                output,
                output_format,
            } => commands::subtitles::run_extract(&input, stream_index, &output, &output_format)?,
        },
        Some(Commands::Video { subcommand }) => match subcommand {
            VideoCommands::EncodeHevc { input, output, expect_source_sha256, receipt_version, preset_json, format } => {
                commands::video::encode_hevc_version(
                    &input, &output, &expect_source_sha256, &preset_json, &format, &receipt_version,
                )?
            }
            VideoCommands::ProbeHevc { preset_json, format } => {
                commands::video::probe_hevc(&preset_json, &format)?
            }
            VideoCommands::CheckHevc { input, preset_json, format } => {
                commands::video::check_hevc(&input, &preset_json, &format)?
            }
            VideoCommands::Capabilities { format } => commands::video::run_capabilities(&format)?,
            VideoCommands::Plan {
                input,
                output,
                preset,
                timeout_seconds,
                capture_limit_bytes,
                progress_interval_ms,
                maximum_output_bytes,
                format,
            } => commands::video::run_plan(
                &input,
                &output,
                preset.into(),
                HandBrakeLimits {
                    timeout_seconds,
                    capture_limit_bytes,
                    progress_interval_ms,
                    maximum_output_bytes,
                },
                &format,
            )?,
            VideoCommands::Transcode {
                input,
                output,
                preset,
                timeout_seconds,
                capture_limit_bytes,
                progress_interval_ms,
                maximum_output_bytes,
                format,
            } => commands::video::run_transcode(
                &input,
                &output,
                preset.into(),
                HandBrakeLimits {
                    timeout_seconds,
                    capture_limit_bytes,
                    progress_interval_ms,
                    maximum_output_bytes,
                },
                &format,
            )?,
        },
        Some(Commands::Capabilities {
            format,
            transforms,
            matrix,
        }) => commands::tools::run_capabilities(transforms.as_deref(), &format, matrix)?,
        Some(Commands::Spec { subcommand }) => match subcommand {
            SpecCommands::Validate { config, format } => {
                commands::spec::run_validate(&config, &format)?
            }
            SpecCommands::Migrate { config, output } => {
                commands::spec::run_migrate(&config, output.as_deref())?
            }
            SpecCommands::Schema { format, output } => {
                commands::spec::run_schema(&format, output.as_deref())?
            }
        },
        Some(Commands::Version) => commands::system::run_version(),
        Some(Commands::Env) => commands::system::run_env(),
        Some(Commands::Doctor {
            strict,
            profile,
            format,
        }) => match profile {
            None => commands::system::run_doctor(strict)?,
            Some(DoctorProfile::CreativePublishing) => commands::system::run_creative_doctor(
                strict,
                format.unwrap_or(DoctorReportFormat::Text),
            )?,
        },
        None => {
            info!("No subcommand provided, defaulting to build");
            match cli.input {
                Some(ref input) => commands::build::run(input, false, None)?,
                None => bail!(
                    "No input provided. Usage: renderflow <config> or renderflow build --config <config>"
                ),
            }
        }
    }

    Ok(())
}

/// Return the existing semantic root-help result without printing, logging,
/// configuration loading or domain work. Decorative presentation stays in the binary.
pub fn root_help_error_from_args(arguments: &[std::ffi::OsString]) -> Option<clap::Error> {
    if arguments.len() != 2 || !(arguments[1] == "--help" || arguments[1] == "-h") {
        return None;
    }
    match Cli::try_parse_from(arguments) {
        Err(e) if e.kind() == clap::error::ErrorKind::DisplayHelp => Some(e),
        _ => None,
    }
}

/// Parse CLI arguments from the process environment, initialize logging,
/// and run the command dispatch.
pub fn run_cli_from_env() -> Result<()> {
    let cli = Cli::parse();
    if !matches!(&cli.command, Some(Commands::Diagnostics { .. })) {
        init_logging(&cli);
    }
    run_cli(cli)
}

#[cfg(test)]
mod tests {
    use super::run_cli;
    use crate::cli::{Cli, Commands};

    #[test]
    fn run_cli_supports_version_subcommand() {
        let cli = Cli {
            command: Some(Commands::Version),
            input: None,
            verbose: false,
            debug: false,
        };
        assert!(run_cli(cli).is_ok());
    }

    // Global subscribers cannot be reset. Run the actual bootstrap in selected
    // child test processes rather than changing the parent test runner's state.
    fn logging_probe(name: &str) -> std::process::Output {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--ignored", "--nocapture", "--test-threads=1"])
            .output()
            .unwrap()
    }

    fn assert_logging_probe(
        output: &std::process::Output,
        debug_expected: bool,
        trace_expected: bool,
    ) {
        assert!(
            output.status.success(),
            "isolated logging probe failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!stdout.contains("bootstrap-probe-"));
        assert!(stderr.contains("bootstrap-probe-info"));
        assert_eq!(stderr.contains("bootstrap-probe-debug"), debug_expected);
        assert_eq!(stderr.contains("bootstrap-probe-trace"), trace_expected);
    }

    fn logging_cli(verbose: bool, debug: bool) -> Cli {
        Cli {
            command: Some(Commands::Version),
            input: None,
            verbose,
            debug,
        }
    }

    fn emit_logging_probe() {
        tracing::info!("bootstrap-probe-info");
        tracing::debug!("bootstrap-probe-debug");
        tracing::trace!("bootstrap-probe-trace");
    }

    #[test]
    fn fresh_logging_keeps_level_precedence_and_stderr_routing() {
        for (name, debug, trace) in [
            ("app::tests::logging_probe_default", false, false),
            ("app::tests::logging_probe_verbose", true, false),
            ("app::tests::logging_probe_debug", true, true),
        ] {
            assert_logging_probe(&logging_probe(name), debug, trace);
        }
    }

    #[test]
    fn repeated_logging_keeps_the_first_subscriber_without_panic() {
        assert_logging_probe(
            &logging_probe("app::tests::logging_probe_repeated"),
            false,
            false,
        );
    }

    #[test]
    fn logging_preserves_an_embedding_callers_subscriber_and_writer() {
        let output = logging_probe("app::tests::logging_probe_embedding");
        assert!(
            output.status.success(),
            "isolated embedding probe failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(!stdout.contains("bootstrap-probe-"));
        assert!(stdout.contains("embedding-probe-completed"));
        assert!(output.stderr.is_empty());
    }

    #[test]
    #[ignore = "invoked only by the isolated logging control"]
    fn logging_probe_default() {
        super::init_logging(&logging_cli(false, false));
        emit_logging_probe();
    }

    #[test]
    #[ignore = "invoked only by the isolated logging control"]
    fn logging_probe_verbose() {
        super::init_logging(&logging_cli(true, false));
        emit_logging_probe();
    }

    #[test]
    #[ignore = "invoked only by the isolated logging control"]
    fn logging_probe_debug() {
        super::init_logging(&logging_cli(true, true));
        emit_logging_probe();
    }

    #[test]
    #[ignore = "invoked only by the isolated logging control"]
    fn logging_probe_repeated() {
        super::init_logging(&logging_cli(false, false));
        super::init_logging(&logging_cli(false, false));
        super::init_logging(&logging_cli(true, true));
        emit_logging_probe();
    }

    #[test]
    #[ignore = "invoked only by the isolated logging control"]
    fn logging_probe_embedding() {
        use std::io::Write;
        use std::sync::{Arc, Mutex};

        #[derive(Clone)]
        struct CallerWriter(Arc<Mutex<Vec<u8>>>);

        impl Write for CallerWriter {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let bytes = Arc::new(Mutex::new(Vec::new()));
        let writer = CallerWriter(Arc::clone(&bytes));
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .without_time()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::set_global_default(subscriber).unwrap();
        super::init_logging(&logging_cli(false, false));
        super::init_logging(&logging_cli(true, false));
        super::init_logging(&logging_cli(true, true));
        emit_logging_probe();

        let retained = bytes.lock().unwrap();
        let rendered = String::from_utf8_lossy(&retained);
        for marker in [
            "bootstrap-probe-info",
            "bootstrap-probe-debug",
            "bootstrap-probe-trace",
        ] {
            assert_eq!(rendered.matches(marker).count(), 1);
        }
        println!("embedding-probe-completed");
    }
}
