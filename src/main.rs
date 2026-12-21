mod checkout;
mod classification;
mod corpus;
mod demo;
mod fixture_git;
mod witness_io;

use clap::{Parser, Subcommand};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Output},
};

#[derive(Parser)]
#[command(
    version,
    about = "Inspect Git history and replay synthetic merge evidence"
)]
struct Cli {
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Check the fixed, in-memory behavioral regression cases and emit JSON.
    VerifyBuiltins,
    /// Report structural evidence only; this does not verify behavior.
    Analyze {
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        #[arg(long)]
        base: Option<String>,
        #[arg(long)]
        left: String,
        #[arg(long)]
        right: String,
    },
    /// Run the built-in warehouse fixture; do not execute arbitrary branch code.
    Demo {
        /// Generate and merge the built-in data-only Git fixture.
        #[arg(long)]
        git: bool,
        #[arg(long)]
        witness: Option<PathBuf>,
    },
    /// Compare two synthetic checkout discount policies in four variants.
    DemoCheckout {
        #[arg(long)]
        witness: Option<PathBuf>,
    },
    /// Reproduce the fixed checkout witness without running Git or app code.
    ReplayCheckout { witness: PathBuf },
    /// Inspect a generated structural conflict without evaluating behavior.
    DemoConflict {
        #[arg(long, value_enum, default_value = "same-line")]
        case: fixture_git::ConflictCase,
        #[arg(long)]
        witness: Option<PathBuf>,
    },
    /// Check a built-in structural report without running any behavioral model.
    ReplayConflict { witness: PathBuf },
    /// Check a built-in fixture witness against a deterministic rerun.
    Replay { witness: PathBuf },
}

#[derive(Serialize)]
struct Report {
    schema_version: u32,
    status: &'static str,
    base: String,
    base_source: &'static str,
    left: String,
    right: String,
    left_changed: BTreeSet<String>,
    right_changed: BTreeSet<String>,
    shared_paths: Vec<String>,
}

type Result<T> = std::result::Result<T, String>;

fn git(repo: &Path, args: &[&str]) -> Result<Output> {
    let mut cmd = Command::new("git");
    cmd.args([
        "--no-pager",
        "--no-optional-locks",
        "--no-replace-objects",
        "-C",
    ])
    .arg(repo)
    .args(args)
    .env("LC_ALL", "C");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_NAMESPACE",
    ] {
        cmd.env_remove(key);
    }
    cmd.output().map_err(|e| format!("could not run Git: {e}"))
}

fn checked(result: Output, purpose: &str) -> Result<String> {
    if !result.status.success() {
        return Err(format!(
            "{purpose}: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    String::from_utf8(result.stdout).map_err(|_| format!("{purpose}: non-UTF-8 Git output"))
}

fn resolve(repo: &Path, revision: &str) -> Result<String> {
    let expression = format!("{revision}^{{commit}}");
    let output = checked(
        git(
            repo,
            &["rev-parse", "--verify", "--end-of-options", &expression],
        )?,
        "resolve commit",
    )?;
    let hash = output.trim();
    if !matches!(hash.len(), 40 | 64) || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Git did not produce a complete commit ID".into());
    }
    Ok(hash.to_owned())
}

fn ensure_ancestor(repo: &Path, base: &str, tip: &str) -> Result<()> {
    let ancestry = git(repo, &["merge-base", "--is-ancestor", base, tip])?;
    match ancestry.status.code() {
        Some(0) => Ok(()),
        Some(1) => Err(format!("explicit base is not an ancestor of {tip}")),
        _ => checked(ancestry, "check ancestry").map(|_| ()),
    }
}

fn changed(repo: &Path, base: &str, tip: &str) -> Result<BTreeSet<String>> {
    let output = checked(
        git(
            repo,
            &[
                "diff",
                "--name-only",
                "-z",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
                "--ignore-submodules=none",
                base,
                tip,
                "--",
            ],
        )?,
        "list changed paths",
    )?;
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}

fn analyze(repo: &Path, base: Option<&str>, left: &str, right: &str) -> Result<Report> {
    let left = resolve(repo, left)?;
    let right = resolve(repo, right)?;
    let (base, base_source) = if let Some(base) = base {
        let base = resolve(repo, base)?;
        ensure_ancestor(repo, &base, &left)?;
        ensure_ancestor(repo, &base, &right)?;
        (base, "explicit_ancestor")
    } else {
        let output = git(repo, &["merge-base", "--all", &left, &right])?;
        if output.status.code() == Some(1) {
            return Err("no merge base found; histories may be unrelated or shallow".into());
        }
        let bases = checked(output, "discover merge base")?;
        let choices: Vec<_> = bases.lines().collect();
        let [base] = choices.as_slice() else {
            return Err(
                "multiple best merge bases; supply an explicit common ancestor to inspect".into(),
            );
        };
        (resolve(repo, base)?, "unique_merge_base")
    };
    let left_changed = changed(repo, &base, &left)?;
    let right_changed = changed(repo, &base, &right)?;
    let shared_paths = left_changed.intersection(&right_changed).cloned().collect();
    Ok(Report {
        schema_version: 1,
        status: "structural_only",
        base,
        base_source,
        left,
        right,
        left_changed,
        right_changed,
        shared_paths,
    })
}

fn run(command: Operation) -> Result<(String, ExitCode)> {
    let result = match command {
        Operation::VerifyBuiltins => {
            let report = corpus::verify();
            return Ok((witness_io::render(&report, None)?, report.exit_code()));
        }
        Operation::Analyze {
            repo,
            base,
            left,
            right,
        } => serde_json::to_string_pretty(&analyze(&repo, base.as_deref(), &left, &right)?),
        Operation::Demo { git, witness } => {
            let witness_data = if git { demo::git_demo()? } else { demo::demo() };
            return Ok((
                witness_io::render(&witness_data, witness.as_deref())?,
                ExitCode::SUCCESS,
            ));
        }
        Operation::DemoCheckout { witness } => {
            return Ok((
                witness_io::render(&checkout::demo(), witness.as_deref())?,
                ExitCode::SUCCESS,
            ));
        }
        Operation::ReplayCheckout { witness } => {
            return Ok(witness_io::replay_result(checkout::read_and_replay(
                &witness,
            )?));
        }
        Operation::DemoConflict { case, witness } => {
            return Ok((
                witness_io::render(&fixture_git::conflict_demo(case)?, witness.as_deref())?,
                ExitCode::SUCCESS,
            ));
        }
        Operation::ReplayConflict { witness } => {
            return Ok(witness_io::replay_result(fixture_git::read_and_replay(
                &witness,
            )?));
        }
        Operation::Replay { witness } => {
            return Ok(witness_io::replay_result(demo::read_and_replay(&witness)?));
        }
    };
    result
        .map(|body| (body, ExitCode::SUCCESS))
        .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok((report, code)) => {
            println!("{report}");
            code
        }
        Err(e) => {
            eprintln!("mergewitness: {e}");
            ExitCode::FAILURE
        }
    }
}
