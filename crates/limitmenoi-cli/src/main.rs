//! `limitmenoi` command-line entry point.

mod cli;

use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use limitmenoi_core::StagedPipeline;
use limitmenoi_core::config::Config;
use limitmenoi_runtime::logging;
use limitmenoi_runtime::service::{self, LogEvents, Service};
use limitmenoi_runtime::sessions::{self, SessionRecorder, SessionSink};
use limitmenoi_storage::filesystem;

use cli::{Cli, Command, ConfigArgs, ConfigCommand, DataCommand, PurgeArgs};

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Start(args) => start(args),
        Command::Config(ConfigCommand::Validate(args)) => validate(&args),
        Command::Config(ConfigCommand::Path) => print_path(),
        Command::Data(DataCommand::Purge(args)) => purge(&args),
        Command::Data(DataCommand::Path(args)) => print_database_path(&args),
    }
}

/// The database path for `args`, or the reason it cannot be determined.
fn database_path(args: &ConfigArgs) -> Result<std::path::PathBuf, String> {
    let config = cli::load_config(args, filesystem::default_config_path())
        .map_err(|error| error.to_string())?;
    sessions::database_path(&config, filesystem::default_data_dir()).ok_or_else(|| {
        "cannot determine the data directory (LOCALAPPDATA/HOME unset); set storage.data_dir"
            .to_string()
    })
}

fn print_database_path(args: &ConfigArgs) -> ExitCode {
    match database_path(args) {
        Ok(path) => {
            println!("{}", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn purge(args: &PurgeArgs) -> ExitCode {
    let result = database_path(&args.config)
        .and_then(|path| cli::purge_database(&path, &args.filter()).map(|outcome| (path, outcome)));
    match result {
        Ok((path, outcome)) => {
            println!("{}", cli::purge_message(&path, outcome));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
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
    // Session records are written on their own thread. The database
    // location and retention are read once, at start.
    let recorder = SessionRecorder::start(
        sessions::database_path(&config, filesystem::default_data_dir()),
        config.session.retention.as_duration(),
    );
    runtime.block_on(run(args, config, recorder.sink()));
    // Writes the records already queued, then stops the writer thread
    // (blocking; this is outside the async runtime).
    recorder.stop();
    // A pipeline abandoned after a timeout may still be running on a
    // blocking thread; do not wait for it at exit (dropping the runtime
    // would).
    runtime.shutdown_background();
    ExitCode::SUCCESS
}

/// Runs until Ctrl-C, reloading on SIGHUP (Unix), then drains and stops.
async fn run(args: ConfigArgs, config: Config, sessions: SessionSink) {
    // Optimization stages arrive in Phase 2; until then every item is
    // returned unchanged.
    let service = Service::start_with_sessions(
        config,
        |cfg, events| StagedPipeline::new(service::policy_resolver(cfg), Vec::new(), events),
        Arc::new(LogEvents),
        sessions,
    );
    eprintln!("limitmenoi: ready (no transports until Phase 3); press Ctrl-C to stop");
    wait_for_shutdown(&service, &args).await;
    service.shutdown().await;
}

/// Waits for Ctrl-C or SIGTERM; SIGHUP reloads the configuration.
#[cfg(unix)]
async fn wait_for_shutdown(service: &Service, args: &ConfigArgs) {
    use tokio::signal::unix::{SignalKind, signal};
    let (Ok(mut hangup), Ok(mut terminate)) = (
        signal(SignalKind::hangup()),
        signal(SignalKind::terminate()),
    ) else {
        eprintln!("limitmenoi: SIGHUP/SIGTERM handling unavailable; stop with Ctrl-C");
        wait_for_ctrl_c().await;
        return;
    };
    // Created once so a Ctrl-C during a reload is not lost.
    let ctrl_c = wait_for_ctrl_c();
    tokio::pin!(ctrl_c);
    loop {
        tokio::select! {
            () = &mut ctrl_c => return,
            _ = terminate.recv() => return,
            _ = hangup.recv() => reload(service, args),
        }
    }
}

/// Reloads from the same sources; on failure the previous configuration
/// stays active.
#[cfg(unix)]
fn reload(service: &Service, args: &ConfigArgs) {
    match cli::load_config(args, filesystem::default_config_path()) {
        Ok(config) => {
            // Invalid configurations are logged by Service::reload itself.
            if let Err(limitmenoi_runtime::service::ReloadError::NotReady(state)) =
                service.reload(Ok(config))
            {
                eprintln!("limitmenoi: reload ignored, service is {state:?}");
            }
        }
        Err(error) => {
            eprintln!("limitmenoi: reload failed, keeping the previous configuration: {error}");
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
