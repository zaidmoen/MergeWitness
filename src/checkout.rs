//! In-memory checkout invariant; never runs Git, a checkout app, or a payment.
use crate::classification::{classify, Status};
use serde::{Deserialize, Serialize};
use std::path::Path;

const VERSION: u32 = 1;
const SOURCE: &str = "built_in_model";
const FIXTURE: &str = "checkout-discount-stack-v1";
const INVARIANT: &str = "Checkout total is nonnegative";
const CAMPAIGN: u16 = 600;
const LOYALTY: u16 = 500;

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    discount_cents: u16,
    total_cents: i32,
}

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct Worlds {
    base: Observation,
    left: Observation,
    right: Observation,
    merged: Observation,
}

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Witness {
    schema_version: u32,
    source: String,
    fixture: String,
    invariant: String,
    subtotal_cents: u16,
    worlds: Worlds,
    status: Status,
}

fn observe(subtotal: u16, campaign: bool, loyalty: bool) -> Observation {
    // Each rule checks eligibility against the original subtotal. Neither
    // applies alone unless the cart covers its full discount.
    let campaign = if campaign && subtotal >= CAMPAIGN {
        CAMPAIGN
    } else {
        0
    };
    let loyalty = if loyalty && subtotal >= LOYALTY {
        LOYALTY
    } else {
        0
    };
    let discount_cents = campaign + loyalty;
    Observation {
        discount_cents,
        total_cents: i32::from(subtotal) - i32::from(discount_cents),
    }
}

fn evaluate(subtotal_cents: u16) -> Witness {
    let [base, left, right, merged] = [(false, false), (true, false), (false, true), (true, true)]
        .map(|(campaign, loyalty)| observe(subtotal_cents, campaign, loyalty));
    let status = classify([&base, &left, &right, &merged].map(|world| world.total_cents < 0));
    Witness {
        schema_version: VERSION,
        source: SOURCE.into(),
        fixture: FIXTURE.into(),
        invariant: INVARIANT.into(),
        subtotal_cents,
        worlds: Worlds {
            base,
            left,
            right,
            merged,
        },
        status,
    }
}

pub(crate) fn scenario_status(subtotal_cents: u16) -> Status {
    evaluate(subtotal_cents).status
}

pub(crate) fn demo() -> Witness {
    evaluate(1000)
}

pub(crate) fn read_and_replay(path: &Path) -> crate::Result<bool> {
    let recorded: Witness = crate::witness_io::read(path)?;
    if recorded.schema_version != VERSION
        || recorded.source != SOURCE
        || recorded.fixture != FIXTURE
    {
        return Err("unsupported checkout witness version, source or fixture".into());
    }
    // Compare against the built-in case, not instructions from the JSON.
    let expected = demo();
    Ok(recorded == expected && expected.status == Status::ConfirmedSyntheticConflict)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_merged_rules_make_the_total_negative() {
        let witness = demo();
        assert_eq!(witness.worlds.base.total_cents, 1000);
        assert_eq!(witness.worlds.left.total_cents, 400);
        assert_eq!(witness.worlds.right.total_cents, 500);
        assert_eq!(witness.worlds.merged.total_cents, -100);
        assert_eq!(witness.status, Status::ConfirmedSyntheticConflict);
    }

    #[test]
    fn ineligible_discounts_and_exact_zero_are_not_conflicts() {
        for subtotal in [499, 500, 599, 1100, 1101, u16::MAX] {
            assert_eq!(evaluate(subtotal).status, Status::NoMergedViolationObserved);
        }
        for subtotal in [600, 1099] {
            assert_eq!(
                evaluate(subtotal).status,
                Status::ConfirmedSyntheticConflict
            );
        }
        assert_eq!(evaluate(1100).worlds.merged.total_cents, 0);
    }
}
