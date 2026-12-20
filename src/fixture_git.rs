//! Git operations restricted to a fresh generated history containing inert data.
use crate::demo::Policy;
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GitEvidence {
    base: String,
    left: String,
    right: String,
    merged: String,
    merge_status: String,
    left_changed: Vec<String>,
    right_changed: Vec<String>,
}

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> crate::Result<Self> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "mergewitness-fixture-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&root).map_err(|e| format!("create temporary fixture: {e}"))?;
        Ok(Self(root))
    }

    fn output(&self, args: &[&str]) -> crate::Result<Output> {
        let mut cmd = Command::new("git");
        cmd.current_dir(&self.0)
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.0.join("unused.gitconfig"))
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00+00:00")
            .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00+00:00")
            .env("LC_ALL", "C")
            .args([
                "-c",
                "user.name=MergeWitness Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "core.autocrlf=false",
                "-c",
                "commit.gpgsign=false",
                "--no-pager",
            ])
            .args(args);
        for key in ["PATH", "SystemRoot"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(OsStr::new(key), value);
            }
        }
        cmd.output().map_err(|e| format!("launch fixture Git: {e}"))
    }

    fn git(&self, args: &[&str]) -> crate::Result<String> {
        crate::checked(self.output(args)?, "fixture Git command")
            .map(|s| s.trim_end_matches(['\r', '\n']).to_owned())
    }

    fn init(&self) -> crate::Result<()> {
        self.git(&[
            "init",
            "--quiet",
            "--template=",
            "--object-format=sha1",
            "--initial-branch=fixture-base",
        ])?;
        Ok(())
    }

    fn write(&self, path: &str, body: &str) -> crate::Result<()> {
        fs::write(self.0.join(path), body).map_err(|e| format!("write fixture data: {e}"))
    }

    fn policy(&self, commit: &str) -> crate::Result<Policy> {
        let flag = |path| match self.git(&["show", &format!("{commit}:{path}")])?.as_str() {
            "false" => Ok(false),
            "true" => Ok(true),
            _ => Err(format!("unexpected fixture flag: {path}")),
        };
        Ok(Policy {
            auto_retry: flag("retry.txt")?,
            per_attempt_key: flag("key-per-attempt.txt")?,
        })
    }

    fn head(&self) -> crate::Result<String> {
        self.git(&["rev-parse", "--verify", "HEAD"])
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn generate() -> crate::Result<(GitEvidence, [Policy; 4])> {
    let fixture = Fixture::new()?;
    fixture.init()?;
    fixture.write("retry.txt", "false\n")?;
    fixture.write("key-per-attempt.txt", "false\n")?;
    fixture.git(&["add", "--", "retry.txt", "key-per-attempt.txt"])?;
    fixture.git(&["commit", "-qm", "Base fixture flags"])?;
    let base = fixture.head()?;

    fixture.git(&["switch", "-qc", "fixture-left"])?;
    fixture.write("retry.txt", "true\n")?;
    fixture.git(&["commit", "-qam", "Enable automatic retry"])?;
    let left = fixture.head()?;

    fixture.git(&["switch", "-qc", "fixture-right", "fixture-base"])?;
    fixture.write("key-per-attempt.txt", "true\n")?;
    fixture.git(&["commit", "-qam", "Use attempt-scoped deduplication"])?;
    let right = fixture.head()?;

    fixture.git(&["switch", "-q", "fixture-left"])?;
    fixture.git(&[
        "merge",
        "--quiet",
        "--no-ff",
        "--strategy=ort",
        "-m",
        "Merge fixture policies",
        "fixture-right",
    ])?;
    let merged = fixture.head()?;
    if fixture.git(&["merge-base", &left, &right])? != base
        || fixture.git(&["rev-list", "--parents", "-n", "1", &merged])?
            != format!("{merged} {left} {right}")
    {
        return Err("fixture ancestry does not match the expected four-commit history".into());
    }
    let changed = |tip: &str| {
        fixture
            .git(&["diff", "--name-only", "--no-renames", &base, tip, "--"])
            .map(|s| s.lines().map(str::to_owned).collect())
    };
    let left_changed = changed(&left)?;
    let right_changed = changed(&right)?;
    let policies = [
        fixture.policy(&base)?,
        fixture.policy(&left)?,
        fixture.policy(&right)?,
        fixture.policy(&merged)?,
    ];
    Ok((
        GitEvidence {
            base,
            left,
            right,
            merged,
            merge_status: "clean".into(),
            left_changed,
            right_changed,
        },
        policies,
    ))
}

#[derive(Debug, PartialEq, Eq)]
enum MergeShape {
    Clean,
    Conflict(Vec<String>),
}

fn inspect_merge(output: Output) -> crate::Result<MergeShape> {
    let code = output.status.code();
    if !matches!(code, Some(0 | 1)) {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "fixture merge-tree failed ({code:?}): {}",
            detail.trim()
        ));
    }

    let data = String::from_utf8(output.stdout)
        .map_err(|_| "fixture merge-tree returned non-UTF-8 output")?;
    let data = data
        .strip_suffix('\0')
        .ok_or("merge-tree output is not NUL-terminated")?;
    let mut fields = data.split('\0');
    let tree = fields.next().ok_or("merge-tree did not return a tree ID")?;
    if tree.len() != 40 || !tree.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("merge-tree did not return a SHA-1 tree ID".into());
    }
    let paths: Vec<_> = fields.collect();
    match (code, paths.as_slice()) {
        (Some(0), []) => Ok(MergeShape::Clean),
        (Some(1), [_, ..]) if paths.iter().all(|path| !path.is_empty()) => Ok(
            MergeShape::Conflict(paths.into_iter().map(str::to_owned).collect()),
        ),
        _ => Err("merge-tree exit status and path list disagree".into()),
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ConflictCase {
    SameLine,
    DeleteModify,
    RenameRename,
    AddAdd,
    RenameDelete,
}

const CONFLICT_VERSION: u32 = 1;
const CONFLICT_SOURCE: &str = "built_in_git_conflict_fixture";

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConflictReport {
    schema_version: u32,
    source: String,
    status: String,
    behavior: String,
    case: ConflictCase,
    base: String,
    left: String,
    right: String,
    conflicted_paths: Vec<String>,
}

pub(crate) fn conflict_demo(case: ConflictCase) -> crate::Result<ConflictReport> {
    let fixture = Fixture::new()?;
    fixture.init()?;
    fixture.write("retry.txt", "disabled\n")?;
    fixture.git(&["add", "--", "retry.txt"])?;
    fixture.git(&["commit", "-qm", "Base retry policy"])?;
    let base = fixture.head()?;

    fixture.git(&["switch", "-qc", "fixture-left"])?;
    let left_message = match case {
        ConflictCase::SameLine => {
            fixture.write("retry.txt", "automatic\n")?;
            "Automatic retry"
        }
        ConflictCase::DeleteModify => {
            fixture.git(&["rm", "--", "retry.txt"])?;
            "Remove the retry policy"
        }
        ConflictCase::RenameRename | ConflictCase::RenameDelete => {
            fixture.git(&["mv", "--", "retry.txt", "retry-left.txt"])?;
            "Rename retry policy for left"
        }
        ConflictCase::AddAdd => {
            fixture.write("new-policy.txt", "automatic\n")?;
            fixture.git(&["add", "--", "new-policy.txt"])?;
            "Add automatic policy"
        }
    };
    fixture.git(&["commit", "-qam", left_message])?;
    let left = fixture.head()?;

    fixture.git(&["switch", "-qc", "fixture-right", "fixture-base"])?;
    let right_message = match case {
        ConflictCase::SameLine | ConflictCase::DeleteModify => {
            fixture.write("retry.txt", "manual\n")?;
            "Manual retry"
        }
        ConflictCase::RenameRename => {
            fixture.git(&["mv", "--", "retry.txt", "retry-right.txt"])?;
            "Rename retry policy for right"
        }
        ConflictCase::AddAdd => {
            fixture.write("new-policy.txt", "manual\n")?;
            fixture.git(&["add", "--", "new-policy.txt"])?;
            "Add manual policy"
        }
        ConflictCase::RenameDelete => {
            fixture.git(&["rm", "--", "retry.txt"])?;
            "Delete retry policy on right"
        }
    };
    fixture.git(&["commit", "-qam", right_message])?;
    let right = fixture.head()?;

    let probe = |left: &str, right: &str| {
        inspect_merge(fixture.output(&[
            "-c",
            "merge.renames=true",
            "merge-tree",
            "--write-tree",
            "--name-only",
            "-z",
            "--no-messages",
            left,
            right,
        ])?)
    };
    let status_before = fixture.git(&["status", "--porcelain=v1"])?;
    let MergeShape::Conflict(mut conflicted_paths) = probe(&left, &right)? else {
        return Err("expected a structural conflict in the built-in fixture".into());
    };
    if fixture.head()? != right || fixture.git(&["status", "--porcelain=v1"])? != status_before {
        return Err("fixture merge-tree unexpectedly changed the checkout".into());
    }
    conflicted_paths.sort_unstable();
    conflicted_paths.dedup();
    Ok(ConflictReport {
        schema_version: CONFLICT_VERSION,
        source: CONFLICT_SOURCE.into(),
        status: "structural_conflict".into(),
        behavior: "unknown".into(),
        case,
        base,
        left,
        right,
        conflicted_paths,
    })
}

pub(crate) fn read_and_replay(path: &Path) -> crate::Result<bool> {
    let recorded: ConflictReport = crate::witness_io::read(path)?;
    if recorded.schema_version != CONFLICT_VERSION || recorded.source != CONFLICT_SOURCE {
        return Err("unsupported structural witness version or source".into());
    }
    // Never pass any path or commit from the record to Git; regenerate a
    // built-in case selected only by the decoded enum.
    Ok(conflict_demo(recorded.case)? == recorded)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    fn result(code: i32, stdout: &str) -> Output {
        Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: b"test diagnostic".to_vec(),
        }
    }

    #[test]
    fn classifies_only_documented_exit_codes_with_expected_shape() {
        let tree = "1234567890abcdef1234567890abcdef12345678";
        let clean = format!("{tree}\0");
        let conflict = format!("{tree}\0retry.txt\0");
        assert_eq!(inspect_merge(result(0, &clean)).unwrap(), MergeShape::Clean);
        assert_eq!(
            inspect_merge(result(1, &conflict)).unwrap(),
            MergeShape::Conflict(vec!["retry.txt".into()])
        );
        assert!(inspect_merge(result(128, &conflict))
            .unwrap_err()
            .contains("test diagnostic"));
        assert!(inspect_merge(result(1, &clean)).is_err());
        assert!(inspect_merge(result(0, &conflict)).is_err());
        assert!(inspect_merge(result(1, "not a tree\0retry.txt\0")).is_err());
    }
}
