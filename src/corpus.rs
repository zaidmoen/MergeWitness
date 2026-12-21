//! A fixed set of in-memory regression cases, not a configurable runner.
use crate::{
    checkout,
    classification::Status,
    demo::{self, WarehouseScenario},
};
use serde::Serialize;
use std::process::ExitCode;

#[derive(Serialize)]
struct Case {
    id: &'static str,
    expected: Status,
    observed: Status,
}

#[derive(Serialize)]
pub(crate) struct Report {
    schema_version: u32,
    scope: &'static str,
    all_matched: bool,
    cases: Vec<Case>,
}

impl Report {
    fn new(cases: Vec<Case>) -> Self {
        Self {
            schema_version: 1,
            scope: "built_in_behavior_corpus",
            all_matched: cases.iter().all(|case| case.expected == case.observed),
            cases,
        }
    }

    pub(crate) fn exit_code(&self) -> ExitCode {
        if self.all_matched {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        }
    }
}

pub(crate) fn verify() -> Report {
    use Status::*;
    use WarehouseScenario::*;

    let cases = vec![
        Case {
            id: "warehouse-lost-reply-retry",
            expected: ConfirmedSyntheticConflict,
            observed: demo::scenario_status(LostReplyRetry),
        },
        Case {
            id: "warehouse-single-send",
            expected: NoMergedViolationObserved,
            observed: demo::scenario_status(SingleSend),
        },
        Case {
            id: "warehouse-two-sends-before-merge",
            expected: PresentBeforeMerge,
            observed: demo::scenario_status(TwoSends),
        },
        Case {
            id: "checkout-stacked-discounts",
            expected: ConfirmedSyntheticConflict,
            observed: checkout::scenario_status(1000),
        },
        Case {
            id: "checkout-exact-zero",
            expected: NoMergedViolationObserved,
            observed: checkout::scenario_status(1100),
        },
    ];
    Report::new(cases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_classification_marks_the_report_unsuccessful() {
        let report = Report::new(vec![Case {
            id: "controlled-mismatch",
            expected: Status::ConfirmedSyntheticConflict,
            observed: Status::PresentBeforeMerge,
        }]);
        assert!(!report.all_matched);
        assert_eq!(report.exit_code(), ExitCode::from(2));
    }
}
