//! Tells whether two filings report a measure on the same basis.
//!
//! When a company sells a business or changes a rule, later filings restate older periods. A number of an
//! older filing and one of a newer filing then do not belong together. The filings themselves show it:
//! many periods appear in two of them, with an equal or with a different value.

use std::collections::BTreeSet;

use rust_decimal::Decimal;

use crate::calendar::Slot;

/// The value that one filing gives for one period.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Observation {
    pub slot: Slot,
    /// Position of the filing in the order of publication.
    pub filing: usize,
    pub value: Decimal,
    /// Largest difference that rounding explains.
    pub tolerance: Decimal,
}

/// What is known about the way between two filings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Path {
    /// A restatement can lie between them.
    Changed,
    /// Nothing shows a restatement, and nothing excludes it.
    Unproven,
    /// Periods with the same value in both sides show that the basis is the same.
    Clear,
}

/// What all filings together say about the basis of one measure. The gap `n` lies between the filing
/// `n` and the next one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Basis {
    clear: BTreeSet<usize>,
    /// Each set has at least one gap with a restatement.
    changed: Vec<BTreeSet<usize>>,
    /// Each period with different values, with the gaps where the change can be.
    restated: Vec<(Slot, BTreeSet<usize>)>,
}

impl Basis {
    /// Compares the filings that report the same period.
    pub fn new(mut observations: Vec<Observation>) -> Self {
        observations.sort_by_key(|seen| (seen.slot, seen.filing));
        let mut clear = BTreeSet::new();
        let mut different = Vec::new();
        for pair in observations.windows(2) {
            let [older, newer] = pair else { continue };
            if older.slot != newer.slot {
                continue;
            }
            let gaps = older.filing..newer.filing;
            if (older.value - newer.value).abs() > older.tolerance.max(newer.tolerance) {
                different.push((older.slot, gaps));
            } else if !older.value.is_zero() {
                clear.extend(gaps);
            }
        }
        let mut changed: Vec<BTreeSet<usize>> = Vec::new();
        let mut restated = Vec::new();
        for (slot, gaps) in different {
            let open: BTreeSet<usize> = gaps.clone().filter(|gap| !clear.contains(gap)).collect();
            if open.is_empty() {
                // Only this period was corrected.
                restated.push((slot, gaps.collect()));
            } else {
                restated.push((slot, open.clone()));
                changed.push(open);
            }
        }
        // A restatement in a narrow place also explains the difference of a wider one.
        changed.sort_by_key(BTreeSet::len);
        let mut narrow: Vec<BTreeSet<usize>> = Vec::new();
        for gaps in changed {
            if !narrow.iter().any(|known| known.is_subset(&gaps)) {
                narrow.push(gaps);
            }
        }
        Self {
            clear,
            changed: narrow,
            restated,
        }
    }

    /// Tells what lies between two filings, for the periods that are used together.
    pub fn between(&self, one: usize, other: usize, slots: &[Slot]) -> Path {
        let gaps: BTreeSet<usize> = (one.min(other)..one.max(other)).collect();
        let changed = self.changed.iter().any(|known| !known.is_disjoint(&gaps));
        // A narrow restatement explains the other periods, but these ones need a proof of their own.
        let restated = self
            .restated
            .iter()
            .any(|(slot, known)| slots.contains(slot) && !known.is_disjoint(&gaps));
        if changed || restated {
            Path::Changed
        } else if gaps.is_subset(&self.clear) {
            Path::Clear
        } else {
            Path::Unproven
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basis(seen: &[(Slot, usize, i64)]) -> Basis {
        Basis::new(
            seen.iter()
                .map(|&(slot, filing, value)| Observation {
                    slot,
                    filing,
                    value: Decimal::from(value),
                    tolerance: Decimal::ONE,
                })
                .collect(),
        )
    }

    /// Filings 0 to 3 are the reports of 2022, 4 to 7 those of 2023 and 8 to 11 those of 2024. The third
    /// quarter of 2023 is the first one without the business that was sold.
    fn sold() -> Vec<(Slot, usize, i64)> {
        vec![
            (Slot::quarter(2022, 1), 0, 100),
            (Slot::quarter(2022, 1), 4, 100),
            (Slot::quarter(2022, 2), 1, 100),
            (Slot::quarter(2022, 2), 5, 100),
            (Slot::to_date(2022, 3), 2, 300),
            (Slot::to_date(2022, 3), 6, 240),
            (Slot::to_date(2022, 4), 3, 400),
            (Slot::to_date(2022, 4), 7, 320),
            (Slot::quarter(2023, 1), 4, 100),
            (Slot::quarter(2023, 1), 8, 80),
        ]
    }

    #[test]
    fn a_restatement_is_found_between_the_right_filings() {
        let basis = basis(&sold());
        assert_eq!(basis.between(1, 5, &[]), Path::Clear);
        assert_eq!(basis.between(3, 2, &[]), Path::Clear);
        assert_eq!(basis.between(5, 6, &[]), Path::Changed);
        assert_eq!(basis.between(3, 7, &[]), Path::Changed);
        // The annual report comes after the change, but no period proves it yet.
        assert_eq!(basis.between(6, 7, &[]), Path::Unproven);
    }

    #[test]
    fn the_report_of_the_next_year_gives_the_proof() {
        let mut seen = sold();
        seen.push((Slot::to_date(2023, 3), 6, 240));
        assert_eq!(basis(&seen).between(6, 7, &[]), Path::Unproven);
        seen.push((Slot::to_date(2023, 3), 10, 241));
        assert_eq!(basis(&seen).between(6, 7, &[]), Path::Clear);
    }

    #[test]
    fn a_difference_without_a_known_place_covers_every_gap() {
        let basis = basis(&[
            (Slot::to_date(2023, 3), 2, 300),
            (Slot::to_date(2023, 3), 6, 240),
        ]);
        assert_eq!(basis.between(2, 3, &[]), Path::Changed);
        assert_eq!(basis.between(5, 6, &[]), Path::Changed);
        assert_eq!(basis.between(6, 7, &[]), Path::Unproven);
    }

    #[test]
    fn a_single_corrected_period_does_not_touch_the_others() {
        let wrong = Slot::quarter(2022, 1);
        let basis = basis(&[
            (wrong, 0, 100),
            (wrong, 4, 90),
            (Slot::to_date(2021, 4), 0, 400),
            (Slot::to_date(2021, 4), 4, 400),
        ]);
        assert_eq!(basis.between(0, 3, &[Slot::to_date(2021, 4)]), Path::Clear);
        assert_eq!(basis.between(0, 3, &[wrong]), Path::Changed);
    }

    /// The filing 3 is the annual report. The filing 4 changes an accounting rule and restates the first
    /// nine months. A sale before the filing 3 must not hide this second restatement.
    #[test]
    fn a_restatement_does_not_hide_a_second_one_in_the_same_period() {
        let year = Slot::to_date(2022, 4);
        let part = Slot::to_date(2022, 3);
        let basis = basis(&[
            (year, 3, 700),
            (year, 5, 660),
            (part, 2, 900),
            (part, 4, 600),
            (Slot::to_date(2023, 3), 4, 800),
            (Slot::to_date(2023, 3), 5, 790),
            (Slot::to_date(2021, 4), 2, 500),
            (Slot::to_date(2021, 4), 3, 450),
        ]);
        assert_eq!(basis.between(3, 4, &[]), Path::Unproven);
        assert_eq!(basis.between(3, 4, &[year, part]), Path::Changed);
    }

    #[test]
    fn equal_zeros_prove_nothing() {
        let basis = basis(&[
            (Slot::quarter(2022, 1), 0, 0),
            (Slot::quarter(2022, 1), 4, 0),
        ]);
        assert_eq!(basis.between(0, 4, &[]), Path::Unproven);
    }
}
