use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    ConfirmedSyntheticConflict,
    PresentBeforeMerge,
    NoMergedViolationObserved,
}

/// A failure present in any unmerged world is not attributable to the merge.
pub(crate) fn classify([base, left, right, merged]: [bool; 4]) -> Status {
    if !merged {
        Status::NoMergedViolationObserved
    } else if base || left || right {
        Status::PresentBeforeMerge
    } else {
        Status::ConfirmedSyntheticConflict
    }
}
