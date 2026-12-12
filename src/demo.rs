//! A built-in deterministic model; this module never executes repository code.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs::File, io::Read, path::Path};

const VERSION: u32 = 1;
const FIXTURE: &str = "warehouse-dispatch-v1";
const INVARIANT: &str = "One order produces at most one dispatch";
const MAX_EVENTS: usize = 64;
const MAX_WITNESS_BYTES: u64 = 65536;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Event {
    SendAndLoseReply,
    RetryPending,
    SendAndReceiveReply,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    dispatches_after_each_event: Vec<usize>,
}

impl Observation {
    fn violates(&self) -> bool {
        self.dispatches_after_each_event
            .last()
            .copied()
            .unwrap_or(0)
            > 1
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct Worlds {
    base: Observation,
    left: Observation,
    right: Observation,
    merged: Observation,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    ConfirmedSyntheticConflict,
    PresentBeforeMerge,
    NoMergedViolationObserved,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Witness {
    schema_version: u32,
    source: String,
    fixture: String,
    invariant: String,
    events: Vec<Event>,
    worlds: Worlds,
    status: Status,
}

#[derive(Clone, Copy)]
struct Policy {
    auto_retry: bool,
    per_attempt_key: bool,
}

fn observe(events: &[Event], policy: Policy) -> Observation {
    let mut dispatches = BTreeSet::new();
    let mut attempt = 0;
    let mut pending = false;
    let mut counts = Vec::with_capacity(events.len());
    for event in events {
        let execute = match event {
            Event::SendAndLoseReply => {
                pending = true;
                true
            }
            Event::SendAndReceiveReply => {
                pending = false;
                true
            }
            Event::RetryPending => {
                let retry = pending && policy.auto_retry;
                if retry {
                    pending = false; // in this fixture the retry receives a successful reply
                }
                retry
            }
        };
        if execute {
            attempt += 1;
            dispatches.insert(if policy.per_attempt_key { attempt } else { 0 });
        }
        counts.push(dispatches.len());
    }
    Observation {
        dispatches_after_each_event: counts,
    }
}

fn classify(worlds: &Worlds) -> Status {
    if !worlds.merged.violates() {
        Status::NoMergedViolationObserved
    } else if worlds.base.violates() || worlds.left.violates() || worlds.right.violates() {
        Status::PresentBeforeMerge
    } else {
        Status::ConfirmedSyntheticConflict
    }
}

fn evaluate(events: Vec<Event>) -> Witness {
    let run = |auto_retry, per_attempt_key| {
        observe(
            &events,
            Policy {
                auto_retry,
                per_attempt_key,
            },
        )
    };
    let worlds = Worlds {
        base: run(false, false),
        left: run(true, false),
        right: run(false, true),
        merged: run(true, true),
    };
    let status = classify(&worlds);
    Witness {
        schema_version: VERSION,
        source: "built_in_model".into(),
        fixture: FIXTURE.into(),
        invariant: INVARIANT.into(),
        events,
        worlds,
        status,
    }
}

pub(crate) fn demo() -> Witness {
    evaluate(vec![Event::SendAndLoseReply, Event::RetryPending])
}

pub(crate) fn read_and_replay(path: &Path) -> Result<bool, String> {
    let file = File::open(path).map_err(|e| format!("open witness: {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_WITNESS_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read witness: {e}"))?;
    if bytes.len() as u64 > MAX_WITNESS_BYTES {
        return Err("witness is larger than 64 KiB".into());
    }
    let witness: Witness =
        serde_json::from_slice(&bytes).map_err(|e| format!("parse witness: {e}"))?;
    if witness.schema_version != VERSION
        || witness.fixture != FIXTURE
        || witness.source != "built_in_model"
    {
        return Err("unsupported witness version, source or fixture".into());
    }
    if witness.events.len() > MAX_EVENTS {
        return Err("witness has too many events".into());
    }
    let expected = evaluate(witness.events.clone());
    Ok(witness == expected && witness.status == Status::ConfirmedSyntheticConflict)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_combined_change_dispatches_twice() {
        let witness = demo();
        let observations = witness.worlds;
        assert_eq!(observations.base.dispatches_after_each_event, [1, 1]);
        assert_eq!(observations.left.dispatches_after_each_event, [1, 1]);
        assert_eq!(observations.right.dispatches_after_each_event, [1, 1]);
        assert_eq!(observations.merged.dispatches_after_each_event, [1, 2]);
        assert_eq!(witness.status, Status::ConfirmedSyntheticConflict);
    }

    #[test]
    fn single_event_is_not_a_conflict() {
        for event in [
            Event::SendAndLoseReply,
            Event::RetryPending,
            Event::SendAndReceiveReply,
        ] {
            assert_eq!(
                evaluate(vec![event]).status,
                Status::NoMergedViolationObserved
            );
        }
    }

    #[test]
    fn standalone_failure_is_not_attributed_to_merge() {
        let witness = evaluate(vec![Event::SendAndReceiveReply, Event::SendAndReceiveReply]);
        assert_eq!(witness.status, Status::PresentBeforeMerge);
    }
}
