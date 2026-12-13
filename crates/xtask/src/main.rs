//! Repository tasks for Paigares, run as `cargo xtask <task>` (alias in `.cargo/config.toml`).
//!
//! - `themes`: resolves the theme palettes into the semantic tokens, runs the contrast gate and writes
//!   `packages/design/generated/themes.{css,json}`; `--check` compares instead of writing.
//! - `codegen`: writes the TypeScript of the API contract (`crates/model`, ts-rs and the `api!`
//!   list) to `packages/api/src/generated/`; `--check` fails while those files are stale.
//! - `licenses`, `sprite`: arrive in milestone M1. Until then they fail with exit code 2, so a CI
//!   step that calls one can never pass by accident; each joins pr-fast together with its
//!   implementation.

mod codegen;
mod themes;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "xtask",
    bin_name = "cargo xtask",
    about = "Paigares repository tasks",
    version
)]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Resolve the themes, run the contrast gate and write packages/design/generated.
    Themes {
        /// Write nothing; fail when a generated file differs or the gate fails.
        #[arg(long)]
        check: bool,
        /// Also fail while a decision in themes/gate.toml is pending.
        #[arg(long)]
        strict: bool,
        /// Print every gate check and every change, not only the summary.
        #[arg(long, short)]
        verbose: bool,
    },
    /// Generate packages/api/src/generated from the Rust API types (needs `pnpm install`).
    Codegen {
        /// Write nothing; fail when a generated file is stale, missing or extra.
        #[arg(long)]
        check: bool,
    },
    /// Licence report for bundled fonts, the model manifest and npm packages (milestone M1).
    Licenses {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
        args: Vec<String>,
    },
    /// Build the Lucide icon sprite (milestone M1).
    Sprite {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
        args: Vec<String>,
    },
}

/// Exit code of a task that does not exist yet: a gate that cannot check anything must fail.
const NOT_IMPLEMENTED: u8 = 2;

/// The repository root: this crate lives in `crates/xtask`.
fn repo_root() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    here.canonicalize().unwrap_or(here)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.task {
        Task::Themes {
            check,
            strict,
            verbose,
        } => {
            match themes::run(
                &repo_root(),
                &themes::Options {
                    check,
                    strict,
                    verbose,
                },
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Task::Codegen { check } => match codegen::run(&repo_root(), &codegen::Options { check }) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        Task::Licenses { .. } | Task::Sprite { .. } => {
            eprintln!("not implemented yet (milestone M1)");
            ExitCode::from(NOT_IMPLEMENTED)
        }
    }
}
