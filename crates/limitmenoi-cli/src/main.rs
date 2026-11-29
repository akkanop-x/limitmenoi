//! `limitmenoi` command-line entry point.

mod cli;

use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use limitmenoi_core::StagedPipeline;
use limitmenoi_core::config::Config;
use limitmenoi_runtime::logging;
use limitmenoi_runtime::service::{LogEvents, Service};
use limitmenoi_storage::filesystem;

use cli::{Cli, Command, ConfigArgs, ConfigCommand};

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Start(args) => start(args),
        Command::Config(ConfigCommand::Validate(args)) => validate(&args),
        Command::Config(ConfigCommand::Path) => print_path(),
    }
}

fn validate(args: &ConfigArgs) -> ExitCode {
    match cli::load_config(args, filesystem::default_config_path()) {
        Ok(_) => {
            println!("configuration is valid");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_path() -> ExitCode {
    match filesystem::default_config_path() {
        Some(path) => {
            println!("{}", path.display());
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("error: cannot determine the configuration directory (APPDATA/HOME unset)");
            ExitCode::FAILURE
        }
    }
}

fn start(args: ConfigArgs) -> ExitCode {
    let config = match cli::load_config(&args, filesystem::default_config_path()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = logging::init(&config) {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("error: cannot start the async runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run(args, config));
    ExitCode::SUCCESS
}

/// Runs until Ctrl-C, reloading on SIGHUP (Unix), then drains and stops.
async fn run(args: ConfigArgs, config: Config) {
    // Optimization stages arrive in Phase 2; until then every item is
    // returned unchanged.
    let service = Service::start(
        config,
        |cfg, events| StagedPipeline::new(cfg.policy.level, Vec::new(), events),
        Arc::new(LogEvents),
    );
    eprintln!("limitmenoi: ready (no transports until Phase 3); press Ctrl-C to stop");
    wait_for_shutdown(&service, &args).await;
    service.shutdown().await;
}

#[cfg(unix)]
async fn wait_for_shutdown(service: &Service, args: &ConfigArgs) {
    use tokio::signal::unix::{SignalKind, signal};
    let Ok(mut hangup) = signal(SignalKind::hangup()) else {
        eprintln!("limitmenoi: SIGHUP reload unavailable");
        wait_for_ctrl_c().await;
        return;
    };
    loop {
        tokio::select! {
            () = wait_for_ctrl_c() => return,
            _ = hangup.recv() => {
                let next = cli::load_config(args, filesystem::default_config_path());
                match next {
                    Ok(config) => {
                        // Errors are logged by Service::reload.
                        let _ = service.reload(Ok(config));
                    }
                    Err(error) => {
                        eprintln!("limitmenoi: reload failed, keeping the previous configuration: {error}");
                    }
                }
            }
        }
    }
}

#[cfg(not(unix))]
async fn wait_for_shutdown(_service: &Service, _args: &ConfigArgs) {
    wait_for_ctrl_c().await;
}

async fn wait_for_ctrl_c() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        eprintln!("limitmenoi: cannot listen for Ctrl-C ({error}); stopping");
    }
}
