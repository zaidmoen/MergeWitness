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
