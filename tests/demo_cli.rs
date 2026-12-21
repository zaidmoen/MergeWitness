use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Case(PathBuf);

impl Case {
    fn new() -> Self {
        let tick = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("mergewitness-demo-{}-{tick}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn run(&self, args: &[&str]) -> Output {
        // An empty working directory verifies that the built-in demo doesn't need a Git checkout.
        Command::new(env!("CARGO_BIN_EXE_mergewitness"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn demo_witness_is_reproducible_and_not_overwritten() {
    let case = Case::new();
    let demo = case.run(&["demo", "--witness", "dispatch.witness"]);
    assert!(demo.status.success(), "{demo:?}");
    let path = case.0.join("dispatch.witness");
    let bytes = fs::read(&path).unwrap();
    let evidence: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        evidence,
        serde_json::from_slice::<Value>(&demo.stdout).unwrap()
    );
    assert_eq!(evidence["status"], "confirmed_synthetic_conflict");
    assert_eq!(
        evidence["worlds"]["merged"]["dispatches_after_each_event"],
        json!([1, 2])
    );
    let replay = case.run(&["replay", "dispatch.witness"]);
    assert!(replay.status.success(), "{replay:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&replay.stdout).unwrap(),
        json!({"reproduced": true})
    );
    assert!(!case
        .run(&["demo", "--witness", "dispatch.witness"])
        .status
        .success());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn replay_rejects_altered_observations_and_unsupported_versions() {
    let case = Case::new();
    let demo = case.run(&["demo"]);
    assert!(demo.status.success());
    let mut value: Value = serde_json::from_slice(&demo.stdout).unwrap();
    value["worlds"]["merged"]["dispatches_after_each_event"] = json!([1, 3]);
    let path = case.0.join("changed.witness");
    fs::write(&path, value.to_string()).unwrap();
    let changed = case.run(&["replay", "changed.witness"]);
    assert_eq!(changed.status.code(), Some(2));
    assert_eq!(
        serde_json::from_slice::<Value>(&changed.stdout).unwrap(),
        json!({"reproduced": false})
    );
    value["schema_version"] = json!(999);
    fs::write(&path, value.to_string()).unwrap();
    let unsupported = case.run(&["replay", "changed.witness"]);
    assert_eq!(unsupported.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unsupported.stderr).contains("unsupported witness"));
}

#[test]
fn replay_rejects_an_oversized_witness() {
    let case = Case::new();
    fs::write(case.0.join("large.witness"), vec![b' '; 65537]).unwrap();
    let result = case.run(&["replay", "large.witness"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("larger than 64 KiB"));
}

#[test]
fn git_demo_replays_a_clean_merge_with_four_exact_commits() {
    let case = Case::new();
    let demo = case.run(&["demo", "--git", "--witness", "git.witness"]);
    assert!(demo.status.success(), "{demo:?}");
    let mut evidence: Value = serde_json::from_slice(&demo.stdout).unwrap();
    assert_eq!(evidence["source"], "built_in_git_fixture");
    assert_eq!(evidence["schema_version"], 2);
    assert_eq!(evidence["git"]["merge_status"], "clean");
    assert_eq!(evidence["git"]["left_changed"], json!(["retry.txt"]));
    assert_eq!(
        evidence["git"]["right_changed"],
        json!(["key-per-attempt.txt"])
    );
    let ids: std::collections::BTreeSet<_> = ["base", "left", "right", "merged"]
        .map(|side| evidence["git"][side].as_str().unwrap())
        .into_iter()
        .collect();
    assert_eq!(ids.len(), 4);
    assert!(ids
        .iter()
        .all(|id| id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit())));
    for side in ["base", "left", "right", "merged"] {
        assert_eq!(
            evidence["worlds"][side]["dispatches_after_each_event"],
            if side == "merged" {
                json!([1, 2])
            } else {
                json!([1, 1])
            }
        );
    }
    assert_eq!(evidence["status"], "confirmed_synthetic_conflict");
    assert!(!case.0.join(".git").exists());
    let path = case.0.join("git.witness");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
        evidence
    );
    assert_eq!(case.run(&["demo", "--git"]).stdout, demo.stdout);
    let replay = case.run(&["replay", "git.witness"]);
    assert!(replay.status.success(), "{replay:?}");

    evidence["git"]["merged"] = evidence["git"]["base"].clone();
    fs::write(path, evidence.to_string()).unwrap();
    assert_eq!(case.run(&["replay", "git.witness"]).status.code(), Some(2));
}

#[test]
fn git_demo_ignores_ambient_repository_configuration() {
    let case = Case::new();
    let result = Command::new(env!("CARGO_BIN_EXE_mergewitness"))
        .current_dir(&case.0)
        .env("GIT_DIR", case.0.join("not-the-fixture"))
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "init.defaultObjectFormat")
        .env("GIT_CONFIG_VALUE_0", "invalid-format")
        .args(["demo", "--git"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(!case.0.join("not-the-fixture").exists());
}

#[test]
fn textual_conflict_has_structural_evidence_but_no_behavioral_verdict() {
    let case = Case::new();
    let output = case.run(&["demo-conflict"]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["source"], "built_in_git_conflict_fixture");
    assert_eq!(report["case"], "same-line");
    assert_eq!(report["status"], "structural_conflict");
    assert_eq!(report["behavior"], "unknown");
    assert_eq!(report["conflicted_paths"], json!(["retry.txt"]));
    assert!(report.get("worlds").is_none());
    assert!(report.get("merged").is_none());
    let ids = ["base", "left", "right"].map(|key| report[key].as_str().unwrap());
    assert!(ids.iter().all(|id| id.len() == 40));
    assert_ne!(ids[0], ids[1]);
    assert_ne!(ids[1], ids[2]);
    assert_ne!(ids[0], ids[2]);
    assert_eq!(case.run(&["demo-conflict"]).stdout, output.stdout);
    assert!(!case.0.join(".git").exists());
}

#[test]
fn generated_delete_modify_and_rename_conflicts_are_structural_only() {
    let case = Case::new();
    for (name, expected) in [
        ("delete-modify", vec!["retry.txt"]),
        (
            "rename-rename",
            vec!["retry-left.txt", "retry-right.txt", "retry.txt"],
        ),
    ] {
        let output = case.run(&["demo-conflict", "--case", name]);
        assert!(output.status.success(), "{output:?}");
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["case"], name);
        assert_eq!(report["status"], "structural_conflict");
        assert_eq!(report["behavior"], "unknown");
        assert!(report.get("worlds").is_none());
        assert!(report.get("merged").is_none());
        let mut paths: Vec<_> = report["conflicted_paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|path| path.as_str().unwrap())
            .collect();
        paths.sort_unstable();
        assert_eq!(paths, expected);
        assert_ne!(report["left"], report["right"]);
        assert_eq!(
            case.run(&["demo-conflict", "--case", name]).stdout,
            output.stdout
        );
    }
    assert!(!case.0.join(".git").exists());
}

#[test]
fn generated_add_add_and_rename_delete_conflicts_are_structural_only() {
    let case = Case::new();
    for (name, path) in [
        ("add-add", "new-policy.txt"),
        ("rename-delete", "retry-left.txt"),
    ] {
        let first = case.run(&["demo-conflict", "--case", name]);
        assert!(first.status.success(), "{first:?}");
        let report: Value = serde_json::from_slice(&first.stdout).unwrap();
        assert_eq!(report["case"], name);
        assert_eq!(report["status"], "structural_conflict");
        assert_eq!(report["behavior"], "unknown");
        assert_eq!(report["conflicted_paths"], json!([path]));
        assert!(report.get("merged").is_none());
        assert!(report.get("worlds").is_none());
        for side in ["left", "right"] {
            assert_ne!(report[side], report["base"]);
        }
        let repeated = case.run(&["demo-conflict", "--case", name]);
        assert!(repeated.status.success(), "{repeated:?}");
        assert_eq!(repeated.stdout, first.stdout);
    }
    assert!(!case.0.join(".git").exists());
}

#[test]
fn structural_witness_replays_every_fixture_without_overwriting_evidence() {
    let case = Case::new();
    for name in [
        "same-line",
        "delete-modify",
        "rename-rename",
        "add-add",
        "rename-delete",
    ] {
        let file = format!("{name}.json");
        let generated = case.run(&["demo-conflict", "--case", name, "--witness", &file]);
        assert!(generated.status.success(), "{generated:?}");
        assert_eq!(
            fs::read(case.0.join(&file)).unwrap(),
            generated.stdout[..generated.stdout.len() - 1]
        );
        let replayed = case.run(&["replay-conflict", &file]);
        assert!(replayed.status.success(), "{replayed:?}");
        assert_eq!(
            serde_json::from_slice::<Value>(&replayed.stdout).unwrap(),
            json!({"reproduced": true})
        );
        let replacement = case.run(&["demo-conflict", "--witness", &file]);
        assert_eq!(replacement.status.code(), Some(1));
        assert_eq!(
            fs::read(case.0.join(&file)).unwrap(),
            generated.stdout[..generated.stdout.len() - 1]
        );
    }
}

#[test]
fn structural_replay_refuses_bad_evidence_and_remains_separate_from_behavior() {
    let case = Case::new();
    let original = case.run(&["demo-conflict"]);
    assert!(original.status.success(), "{original:?}");
    let mut report: Value = serde_json::from_slice(&original.stdout).unwrap();
    let file = case.0.join("evidence");
    report["conflicted_paths"] = json!(["wrong.txt"]);
    fs::write(&file, report.to_string()).unwrap();
    let mismatch = case.run(&["replay-conflict", "evidence"]);
    assert_eq!(mismatch.status.code(), Some(2));
    assert_eq!(
        serde_json::from_slice::<Value>(&mismatch.stdout).unwrap(),
        json!({"reproduced": false})
    );
    report["schema_version"] = json!(99);
    fs::write(&file, report.to_string()).unwrap();
    assert_eq!(
        case.run(&["replay-conflict", "evidence"]).status.code(),
        Some(1)
    );
    fs::write(&file, &original.stdout).unwrap();
    assert_eq!(case.run(&["replay", "evidence"]).status.code(), Some(1));
    let model = case.run(&["demo"]);
    assert!(model.status.success(), "{model:?}");
    fs::write(&file, &model.stdout).unwrap();
    assert_eq!(
        case.run(&["replay-conflict", "evidence"]).status.code(),
        Some(1)
    );
    fs::write(file, vec![b' '; 65_537]).unwrap();
    let oversized = case.run(&["replay-conflict", "evidence"]);
    assert_eq!(oversized.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&oversized.stderr).contains("larger than 64 KiB"));
}

#[test]
fn checkout_evidence_round_trips_without_git_and_rejects_modified_data() {
    let case = Case::new();
    let run_without_git = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mergewitness"))
            .current_dir(&case.0)
            .env("PATH", &case.0)
            .args(args)
            .output()
            .unwrap()
    };
    let path = case.0.join("checkout.json");
    let generated = run_without_git(&["demo-checkout", "--witness", "checkout.json"]);
    assert!(generated.status.success(), "{generated:?}");
    let bytes = fs::read(&path).unwrap();
    let mut evidence: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(evidence["status"], "confirmed_synthetic_conflict");
    assert_eq!(evidence["worlds"]["merged"]["total_cents"], -100);
    let replay = run_without_git(&["replay-checkout", "checkout.json"]);
    assert_eq!(replay.status.code(), Some(0), "{replay:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&replay.stdout).unwrap(),
        json!({"reproduced":true})
    );
    let overwrite = run_without_git(&["demo-checkout", "--witness", "checkout.json"]);
    assert_eq!(overwrite.status.code(), Some(1));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(
        case.run(&["replay", "checkout.json"]).status.code(),
        Some(1)
    );
    assert_eq!(
        case.run(&["replay-conflict", "checkout.json"])
            .status
            .code(),
        Some(1)
    );

    evidence["worlds"]["merged"]["total_cents"] = json!(0);
    fs::write(&path, serde_json::to_vec(&evidence).unwrap()).unwrap();
    assert_eq!(
        run_without_git(&["replay-checkout", "checkout.json"])
            .status
            .code(),
        Some(2)
    );
    evidence["schema_version"] = json!(99);
    fs::write(&path, serde_json::to_vec(&evidence).unwrap()).unwrap();
    assert_eq!(
        run_without_git(&["replay-checkout", "checkout.json"])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn built_in_corpus_reports_both_conflicts_and_controls_without_git() {
    let case = Case::new();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_mergewitness"))
            .current_dir(&case.0)
            .env("PATH", &case.0)
            .arg("verify-builtins")
            .output()
            .unwrap()
    };
    let first = run();
    assert_eq!(first.status.code(), Some(0), "{first:?}");
    assert_eq!(first.stdout, run().stdout);
    let report: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["scope"], "built_in_behavior_corpus");
    assert_eq!(report["all_matched"], true);
    let cases = report["cases"].as_array().unwrap();
    let expected = [
        ("warehouse-lost-reply-retry", "confirmed_synthetic_conflict"),
        ("warehouse-single-send", "no_merged_violation_observed"),
        ("warehouse-two-sends-before-merge", "present_before_merge"),
        ("checkout-stacked-discounts", "confirmed_synthetic_conflict"),
        ("checkout-exact-zero", "no_merged_violation_observed"),
    ];
    assert_eq!(cases.len(), expected.len());
    for (case, (id, status)) in cases.iter().zip(expected) {
        assert_eq!(case["id"], id);
        assert_eq!(case["expected"], status);
        assert_eq!(case["observed"], status);
    }
    assert!(fs::read_dir(&case.0).unwrap().next().is_none());
}
