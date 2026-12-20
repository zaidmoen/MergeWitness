use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("mergewitness-test-{}-{stamp}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let fixture = Self(path);
        fixture.git(&["init", "-b", "base"]);
        fixture.git(&["config", "user.name", "MergeWitness Test"]);
        fixture.git(&["config", "user.email", "mergewitness@example.invalid"]);
        fixture.git(&["config", "core.hooksPath", "no-hooks"]);
        fixture.write("shared.txt", "base\n");
        fixture.commit("initial");
        fixture.git(&["switch", "-c", "left"]);
        fixture.write("shared.txt", "left\n");
        fixture.write("left only.txt", "left\n");
        fixture.commit("left patch");
        fixture.git(&["switch", "-c", "right", "base"]);
        fixture.write("shared.txt", "right\n");
        fixture.write("right only.txt", "right\n");
        fixture.commit("right patch");
        fixture
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim_end().into()
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "."]);
        self.git(&["commit", "-m", message]);
    }

    fn analyze(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_mergewitness"))
            .args(["analyze", "--repo"])
            .arg(&self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn report(&self, args: &[&str]) -> Value {
        let out = self.analyze(args);
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reports_resolved_ids_and_shared_paths_without_touching_dirty_checkout() {
    let f = Fixture::new();
    f.write("shared.txt", "local edit\n");
    let status_before = f.git(&["status", "--porcelain=v1"]);
    let head_before = f.git(&["rev-parse", "HEAD"]);
    let result = f.report(&["--left", "left", "--right", "right"]);
    assert_eq!(result["schema_version"], 1);
    assert_eq!(result["status"], "structural_only");
    assert_eq!(result["base_source"], "unique_merge_base");
    for name in ["base", "left", "right"] {
        assert_eq!(result[name], f.git(&["rev-parse", name]));
    }
    assert_eq!(
        result["left_changed"],
        serde_json::json!(["left only.txt", "shared.txt"])
    );
    assert_eq!(
        result["right_changed"],
        serde_json::json!(["right only.txt", "shared.txt"])
    );
    assert_eq!(result["shared_paths"], serde_json::json!(["shared.txt"]));
    assert_eq!(f.git(&["status", "--porcelain=v1"]), status_before);
    assert_eq!(f.git(&["rev-parse", "HEAD"]), head_before);
    assert_eq!(
        fs::read_to_string(f.0.join("shared.txt")).unwrap(),
        "local edit\n"
    );
}

#[test]
fn accepts_explicit_common_ancestor_but_rejects_other_refs() {
    let f = Fixture::new();
    let result = f.report(&["--left", "left", "--right", "right", "--base", "base"]);
    assert_eq!(result["base_source"], "explicit_ancestor");
    let err = f.analyze(&["--left", "left", "--right", "right", "--base", "left"]);
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("not an ancestor"));
}

#[test]
fn rejects_invalid_refs_and_handles_identical_tips() {
    let f = Fixture::new();
    let bad = f.analyze(&["--left=--help", "--right", "right"]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("resolve commit"));
    let same = f.report(&["--left", "right", "--right", "right"]);
    assert_eq!(same["shared_paths"], serde_json::json!([]));
    assert_eq!(same["left_changed"], serde_json::json!([]));
}

#[test]
fn criss_cross_requires_an_explicit_base() {
    let f = Fixture::new();
    let left = f.git(&["rev-parse", "left"]);
    let right = f.git(&["rev-parse", "right"]);
    let tree = f.git(&["rev-parse", "base^{tree}"]);
    let crossed_left = f.git(&[
        "commit-tree",
        &tree,
        "-p",
        &left,
        "-p",
        &right,
        "-m",
        "left merge",
    ]);
    let crossed_right = f.git(&[
        "commit-tree",
        &tree,
        "-p",
        &right,
        "-p",
        &left,
        "-m",
        "right merge",
    ]);
    let result = f.analyze(&["--left", &crossed_left, "--right", &crossed_right]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("multiple best merge bases"));
    let with_base = f.report(&[
        "--left",
        &crossed_left,
        "--right",
        &crossed_right,
        "--base",
        "base",
    ]);
    assert_eq!(with_base["base_source"], "explicit_ancestor");
}
