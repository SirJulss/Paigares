//! `paigares`: the command line of the home server.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use paigares_model::DeviceId;
use paigares_model::hub::{
    AccountCreate, AccountInfo, DeviceInfo, DeviceList, DeviceRevoke, HubCall, PairCode,
    PairCodeCreate,
};
use paigares_server::admin::{self, AdminError};
use paigares_server::{AppState, Config, Listen, bind, run};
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
    /// Import Paigares 0.3 notes into a data directory and check the result. 0.3 is only read;
    /// each notebook is imported once, so running it again brings only new ones. Close the app
    /// on that data directory first.
    #[command(name = "import-v03")]
    ImportV03(ImportArgs),
    /// Back up a data directory while the app or the server may be running: one consistent copy
    /// of the database, every blob and a manifest with their BLAKE3 hashes. The backup appears
    /// under TARGET only when it is complete.
    Backup(BackupArgs),
    /// Check a backup: the manifest, every hash, the database's integrity, every document and
    /// every blob the documents need. Exits 0 when all is good, 1 on a defect, 2 when the check
    /// cannot run.
    Verify(VerifyArgs),
    /// Check a backup, then make it the data directory. Close the app or stop the server on
    /// that directory first.
    Restore(RestoreArgs),
    /// The owner account of the running server.
    #[command(subcommand)]
    User(UserCommand),
    /// Show a pairing code for a new device: valid for 10 minutes and one device.
    Pair(ConfigArgs),
    /// The paired devices of the running server.
    #[command(subcommand)]
    Device(DeviceCommand),
    /// The models that read handwriting: list them, or download one into a data directory.
    Models(ModelsArgs),
}

#[derive(Debug, Args)]
struct ModelsArgs {
    #[command(subcommand)]
    command: ModelsCommand,
}

#[derive(Debug, Subcommand)]
enum ModelsCommand {
    /// List the models of the manifest with their sizes and licences.
    List,
    /// Download a model and its image projector from Hugging Face into `<DATA>/models`. Each
    /// file is checked against the SHA-256 the manifest pins; an interrupted download
    /// continues where it stopped. Needs `curl`. Exits 0 when the files are in place, 1 when
    /// the download failed, 2 for a model the manifest does not have.
    Fetch(FetchArgs),
}

#[derive(Debug, Args)]
struct FetchArgs {
    /// The data directory (the app's `PAIGARES_DATA_DIR`, or the server's data directory).
    #[arg(long, value_name = "DIR")]
    data: PathBuf,
    /// The model's id in the manifest [default: the reader in use].
    #[arg(long, value_name = "ID")]
    model: Option<String>,
    /// Accept the licence notice of a model trained on non-commercial data.
    #[arg(long)]
    accept_licence: bool,
}

#[derive(Debug, Args)]
struct BackupArgs {
    /// The data directory (the app's `PAIGARES_DATA_DIR`, or the server's data directory).
    #[arg(value_name = "DATA")]
    data: PathBuf,
    /// Where the backup goes; must not exist yet. Use a local disk: on an NFS or SMB share
    /// whose file locks are unreliable, removing what killed backups left is not safe.
    #[arg(value_name = "TARGET")]
    target: PathBuf,
}

#[derive(Debug, Args)]
struct VerifyArgs {
    /// The backup directory.
    #[arg(value_name = "BACKUP")]
    backup: PathBuf,
}

#[derive(Debug, Args)]
struct RestoreArgs {
    /// The backup directory.
    #[arg(value_name = "BACKUP")]
    backup: PathBuf,
    /// The data directory to restore into; it must be missing or empty.
    #[arg(value_name = "DATA")]
    data: PathBuf,
    /// Restore into a data directory that is not empty: it is moved aside to
    /// `<DATA>.before-restore-<time>`, never deleted.
    #[arg(long)]
    replace: bool,
}

#[derive(Debug, Subcommand)]
enum UserCommand {
    /// Create the owner account; a server has one.
    Add {
        /// The owner's name.
        #[arg(long)]
        name: String,
        #[command(flatten)]
        config: ConfigArgs,
    },
    /// Show the owner account.
    Show(ConfigArgs),
}

#[derive(Debug, Subcommand)]
enum DeviceCommand {
    /// List the paired devices.
    List(ConfigArgs),
    /// Revoke a device: its token stops working and its connections end. Its notes stay on it.
    Revoke {
        /// The device id, as `device list` shows it.
        #[arg(value_name = "DEVICE")]
        device: String,
        #[command(flatten)]
        config: ConfigArgs,
    },
}

/// Which server: the one whose data directory the configuration names.
#[derive(Debug, Args)]
struct ConfigArgs {
    /// Configuration file [default: /data/paigares.toml, if it exists].
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct ImportArgs {
    /// The 0.3 folder (`~/Paigares`, or the data folder of a 0.3 hub).
    #[arg(value_name = "DIR")]
    root: PathBuf,
    /// The Paigares data directory to import into (the app's `PAIGARES_DATA_DIR`).
    #[arg(long, value_name = "DIR")]
    data: PathBuf,
    /// Write the report as JSON to this file. It names places (notebook, page, stroke), never
    /// note content.
    #[arg(long, value_name = "FILE")]
    report: Option<PathBuf>,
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
        Command::ImportV03(args) => run_import(args),
        Command::Backup(args) => run_backup(args),
        Command::Verify(args) => run_verify(args),
        Command::Restore(args) => run_restore(args),
        Command::Models(args) => match args.command {
            ModelsCommand::List => run_models_list(),
            ModelsCommand::Fetch(args) => run_models_fetch(args),
        },
        Command::User(UserCommand::Add { name, config }) => {
            let call = HubCall::AccountCreate(AccountCreate { name });
            admin_run(&config, &call, |v: AccountInfo| {
                println!("Account created for {} (user {}).", v.name, v.user);
                println!("Pair a device with `paigares pair`.");
            })
        }
        Command::User(UserCommand::Show(config)) => {
            let call = HubCall::AccountGet(paigares_model::hub::AccountGet {});
            admin_run(&config, &call, |v: Option<AccountInfo>| match v {
                Some(a) => println!("{} (user {}, library {})", a.name, a.user, a.library),
                None => println!("No account yet: create it with `paigares user add`."),
            })
        }
        Command::Pair(config) => {
            let call = HubCall::PairCodeCreate(PairCodeCreate {});
            admin_run(&config, &call, |v: PairCode| {
                println!("{}", v.code);
                println!("Type this code on the new device within 10 minutes. It works once.");
            })
        }
        Command::Device(DeviceCommand::List(config)) => {
            let call = HubCall::DeviceList(DeviceList {});
            admin_run(&config, &call, |v: Vec<DeviceInfo>| {
                if v.is_empty() {
                    println!("No devices yet: pair one with `paigares pair`.");
                }
                if !v.is_empty() {
                    println!(
                        "{:<36}  {:<8}  {:<7}  {:<36}  name",
                        "id", "platform", "state", "paired by"
                    );
                }
                for d in v {
                    let state = if d.revoked.is_some() {
                        "revoked"
                    } else {
                        "active"
                    };
                    let by = d.paired_by.to_string();
                    println!(
                        "{:<36}  {:<8}  {:<7}  {by:<36}  {}",
                        d.id.to_string(),
                        d.platform,
                        state,
                        d.name
                    );
                }
            })
        }
        Command::Device(DeviceCommand::Revoke { device, config }) => {
            let Ok(device) = device.trim().parse::<DeviceId>() else {
                eprintln!("paigares: {device:?} is not a device id; see `paigares device list`");
                return ExitCode::from(2);
            };
            let call = HubCall::DeviceRevoke(DeviceRevoke { device });
            admin_run(&config, &call, |v: Vec<DeviceInfo>| {
                for (i, d) in v.iter().enumerate() {
                    if i == 0 {
                        println!("Revoked {} ({}).", d.id, d.name);
                    } else {
                        println!("Revoked {} ({}), paired through it.", d.id, d.name);
                    }
                }
            })
        }
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.2} GB", bytes as f64 / 1e9)
}

fn run_models_list() -> ExitCode {
    use paigares_recognize::manifest::{Tier, manifest};
    for spec in manifest().runnable() {
        let tier = match spec.model.tier {
            Some(Tier::Default) => "default",
            Some(Tier::Fallback) => "fallback",
            Some(Tier::Candidate) => "candidate",
            Some(Tier::Small) => "small",
            Some(Tier::OptIn) => "opt-in",
            None => "",
        };
        let nc = if spec.model.nc_trained {
            ", trained on non-commercial data"
        } else {
            ""
        };
        println!(
            "{:<28} {:<10} {:>8}  {}{nc}",
            spec.id(),
            tier,
            gib(spec.model.size + spec.projector.size),
            spec.model.licence
        );
    }
    ExitCode::SUCCESS
}

fn run_models_fetch(args: FetchArgs) -> ExitCode {
    use paigares_recognize::download::{CurlSource, fetch_model, file_path, models_dir};
    use paigares_recognize::manifest::manifest;

    let manifest = manifest();
    let spec = match &args.model {
        Some(id) => match manifest.model(id) {
            Some(spec) => spec,
            None => {
                eprintln!("paigares: the manifest has no model {id:?}; see `paigares models list`");
                return ExitCode::from(2);
            }
        },
        None => manifest.default_reader(),
    };
    if spec.model.nc_trained && !args.accept_licence {
        eprintln!(
            "paigares: {} was trained on data under a non-commercial licence (CC BY-NC-SA 4.0). \
             Use it for private study only; add --accept-licence to download it.",
            spec.id()
        );
        return ExitCode::from(2);
    }
    let dir = models_dir(&args.data);
    let mut last = (String::new(), u64::MAX);
    let mut progress = |p: paigares_recognize::download::Progress<'_>| {
        let percent = p
            .done
            .saturating_mul(100)
            .checked_div(p.total)
            .unwrap_or(100);
        if last != (p.id.to_string(), percent) {
            last = (p.id.to_string(), percent);
            eprintln!("{}: {percent} % of {}", p.id, gib(p.total));
        }
    };
    let cancel = paigares_model::CancelToken::new();
    match fetch_model(
        &spec,
        &dir,
        &mut CurlSource::default(),
        &cancel,
        &mut progress,
    ) {
        Ok(()) => {
            for entry in spec.files() {
                println!("{}", file_path(&dir, entry).display());
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("paigares: {e}");
            ExitCode::FAILURE
        }
    }
}

fn path(p: &std::path::Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Says why a backup command could not run; exit code 2.
fn cannot(what: &str, e: &paigares_model::ApiError) -> ExitCode {
    let why = match e.msg_key.as_str() {
        "error.backup_no_database" => "the data directory holds no Paigares database".to_owned(),
        "error.backup_target_exists" => "the target exists already".to_owned(),
        "error.backup_parent_missing" => "the directory it goes into does not exist".to_owned(),
        "error.backup_not_found" => "the backup directory does not exist".to_owned(),
        "error.restore_in_use" => {
            "the data directory is in use; close the app or stop the server first".to_owned()
        }
        "error.restore_running" => {
            "a restore is replacing the data directory; try again when it is done".to_owned()
        }
        "error.restore_not_empty" => {
            "the data directory is not empty; add --replace to move it aside".to_owned()
        }
        "error.restore_not_a_directory" => "the data path is not a directory".to_owned(),
        "error.restore_not_paigares" => {
            "the folder is not a Paigares data directory; --replace only moves an empty folder \
             or a data directory aside"
                .to_owned()
        }
        "error.restore_copy_defective" => format!(
            "an interrupted restore left a copy that now fails the check, so it is not used; \
             it stays at {} and the earlier data directory stays beside it",
            match e.params.get("copy") {
                Some(paigares_model::ErrorParam::Text(c)) => paigares_model::backup::escape(c),
                _ => "its place".to_owned(),
            }
        ),
        "error.restore_unfinished" => format!(
            "the restore stopped half way and could not put the earlier data directory back; \
             the checked copy waits beside it, and the next start of the app or server, or the \
             next restore, puts it in place{}",
            match e.params.get("aside") {
                Some(paigares_model::ErrorParam::Text(a)) => format!(
                    "; the earlier data directory is {}",
                    paigares_model::backup::escape(a)
                ),
                _ => String::new(),
            }
        ),
        "error.backup_changed" => "the backup changed while it was copied".to_owned(),
        _ => format!("{e} {:?}", e.params),
    };
    eprintln!("paigares: {what}: {why}");
    ExitCode::from(2)
}

/// Exit codes: 0 when the backup is complete, 1 when a blob in the data directory is damaged
/// (the backup keeps it as it is), 2 when no backup was written.
fn run_backup(args: BackupArgs) -> ExitCode {
    use paigares_model::backup::BackupCreate;
    match paigares_core::backup::backup(&BackupCreate {
        data: path(&args.data),
        target: path(&args.target),
    }) {
        Ok(report) => {
            print!("{}", report.text());
            if report.defects.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => cannot("the backup failed", &e),
    }
}

/// Exit codes: 0 when the backup is good, 1 on a defect, 2 when the check cannot run.
fn run_verify(args: VerifyArgs) -> ExitCode {
    use paigares_model::backup::BackupVerify;
    match paigares_core::backup::verify(&BackupVerify {
        backup: path(&args.backup),
    }) {
        Ok(report) => {
            print!("{}", report.text());
            if report.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => cannot("the check could not run", &e),
    }
}

/// Exit codes: 0 when restored, 1 when the backup has a defect, 2 when the restore cannot run.
/// With 1 and 2 the data directory is as it was, except after `error.restore_unfinished`, whose
/// message says where things are.
fn run_restore(args: RestoreArgs) -> ExitCode {
    use paigares_model::backup::BackupRestore;
    match paigares_core::backup::restore(&BackupRestore {
        backup: path(&args.backup),
        data: path(&args.data),
        replace: args.replace,
    }) {
        Ok(report) => {
            print!("{}", report.text());
            if report.restored {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => cannot("the restore failed", &e),
    }
}

/// Loads the configuration like `serve` does: the file, then the environment.
fn load_config(path: Option<&std::path::Path>) -> Result<Config, String> {
    // Variables that are not valid UTF-8 cannot be overrides; skip them instead of panicking.
    let env: BTreeMap<String, String> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect();
    Config::load(path, &env).map_err(|e| e.to_string())
}

/// Runs an operation on the running server and prints its answer. Exit codes: 0 done, 1
/// refused, 2 no server or a broken answer.
fn admin_run<T: serde::de::DeserializeOwned>(
    args: &ConfigArgs,
    call: &HubCall,
    print: impl FnOnce(T),
) -> ExitCode {
    let config = match load_config(args.config.as_deref()) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("paigares: {e}");
            return ExitCode::from(2);
        }
    };
    match admin::call(&config.server.data_dir, call) {
        Ok(value) => match serde_json::from_value(value) {
            Ok(v) => {
                print(v);
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("paigares: the server's answer is broken: {e}");
                ExitCode::from(2)
            }
        },
        Err(AdminError::Refused(e)) => {
            eprintln!("paigares: {} {:?}", e.msg_key, e.params);
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("paigares: {e}");
            ExitCode::from(2)
        }
    }
}

/// Exit codes: 0 when the result matches the 0.3 data, 1 when the report has an error
/// deviation, 2 when the import could not run.
fn run_import(args: ImportArgs) -> ExitCode {
    use paigares_core::Core;
    use paigares_model::CoreRole;
    use paigares_model::import::ImportV03;
    use paigares_model::ops::SessionOpen;

    let result = Core::open(CoreRole::Device, &args.data).and_then(|core| {
        let session = core.run(&SessionOpen {}, None)?.session;
        core.run(
            &ImportV03 {
                session,
                root: args.root.to_string_lossy().into_owned(),
            },
            None,
        )
    });
    let report = match result {
        Ok(report) => report,
        Err(e) => {
            eprintln!("paigares: the import failed: {e} {:?}", e.params);
            return ExitCode::from(2);
        }
    };
    print!("{}", report.text());
    if let Some(path) = &args.report {
        let written = serde_json::to_vec_pretty(&report)
            .map_err(std::io::Error::other)
            .and_then(|json| std::fs::write(path, json));
        if let Err(e) = written {
            eprintln!("paigares: cannot write the report {}: {e}", path.display());
            return ExitCode::from(2);
        }
    }
    if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run_serve(args: ServeArgs) -> ExitCode {
    let mut config = match load_config(args.config.as_deref()) {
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
        run(state, bound, shutdown_signal())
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
