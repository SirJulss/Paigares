//! `paigares`: the command line of the home server.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use paigares_server::{AppState, Config, Listen, bind, router, serve};
use tracing_subscriber::EnvFilter;

/// The Paigares home server: syncs your devices, serves the web UI and can read handwriting.
#[derive(Debug, Parser)]
#[command(name = "paigares", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the server.
    Serve(ServeArgs),
}

#[derive(Debug, Args)]
struct ServeArgs {
    /// Configuration file [default: /data/paigares.toml, if it exists].
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Listen here instead of `server.listen`: `unix:<path>` or a loopback `<ip>:<port>`.
    #[arg(long, value_name = "ADDR", value_parser = Listen::parse)]
    listen: Option<Listen>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    match cli.command {
        Command::Serve(args) => run_serve(args),
    }
}

fn run_serve(args: ServeArgs) -> ExitCode {
    // Variables that are not valid UTF-8 cannot be overrides; skip them instead of panicking.
    let env: BTreeMap<String, String> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect();
    let mut config = match Config::load(args.config.as_deref(), &env) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("paigares: {e}");
            return ExitCode::from(2);
        }
    };
    if let Some(listen) = args.listen {
        config.server.listen = listen;
        if let Err(e) = config.validate() {
            eprintln!("paigares: {e}");
            return ExitCode::from(2);
        }
    }
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("paigares: cannot start the async runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    // The data directory first: a server that cannot keep its identity must not take the socket.
    let state = match AppState::open(&config) {
        Ok(state) => state,
        Err(e) => {
            eprintln!(
                "paigares: cannot use the data directory {}: {e} (for a local run set \
                 PAIGARES_SERVER_DATA_DIR to a writable directory)",
                config.server.data_dir.display()
            );
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async {
        let bound = bind(&config.server.listen).await.map_err(|e| {
            format!(
                "cannot listen on {}: {e} (for a local run set PAIGARES_SERVER_LISTEN=127.0.0.1:8795)",
                config.server.listen
            )
        })?;
        tracing::info!(
            listen = %bound.describe(),
            web = ?config.web_mode(),
            recognition = ?config.recognition.mode,
            "paigares {} serving",
            env!("CARGO_PKG_VERSION"),
        );
        let app = router(state);
        serve(bound, app, shutdown_signal())
            .await
            .map_err(|e| format!("server stopped: {e}"))
    });
    match result {
        Ok(()) => {
            tracing::info!("stopped");
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("paigares: {msg}");
            ExitCode::FAILURE
        }
    }
}

/// Completes on Ctrl+C or, on Unix, SIGTERM (what `docker stop` sends).
async fn shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
