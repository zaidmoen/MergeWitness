//! Git operations restricted to a fresh generated history containing inert data.
use crate::demo::Policy;
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs,
    path::PathBuf,
    process::Command,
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

    fn git(&self, args: &[&str]) -> crate::Result<String> {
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
        crate::checked(
            cmd.output()
                .map_err(|e| format!("launch fixture Git: {e}"))?,
            "fixture Git command",
        )
        .map(|s| s.trim_end_matches(['\r', '\n']).to_owned())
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
    fixture.git(&[
        "init",
        "--quiet",
        "--template=",
        "--object-format=sha1",
        "--initial-branch=fixture-base",
    ])?;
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
