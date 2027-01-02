//! Reasons for the differences that remain after a comparison.
//!
//! A person writes each reason after reading the filing. A difference without a reason stops the build.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rust_decimal::Decimal;
use serde::Deserialize;

use crate::compare::{Check, Comparison, Difference};

/// The file with all reasons.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Explanations {
    /// In the order of the file.
    #[serde(rename = "explanation", default)]
    pub explanations: Vec<Explanation>,
}

/// Why some numbers of one company differ although each of them is right.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Explanation {
    /// Identifier of the company.
    pub company: String,
    /// The comparison that finds the difference.
    pub check: Check,
    /// Measures, or tags for raw numbers.
    pub items: Vec<String>,
    /// Names of the columns, for example `2024Q3`, or filings for raw numbers.
    pub periods: Vec<String>,
    /// Largest difference that the reason covers.
    pub largest: Decimal,
    /// What happened.
    pub reason: String,
    /// Address of a filing that shows it.
    pub filing: String,
}

impl Explanation {
    fn covers(&self, company: &str, difference: &Difference) -> bool {
        self.company == company
            && self.check == difference.check
            && self.items.contains(&difference.item)
            && self.periods.contains(&difference.period)
            && difference.size() <= self.largest
    }
}

/// The readable result for one company.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// All differences with their sizes and reasons.
    pub text: String,
    /// Number of differences without a reason, and of reasons that nothing needs.
    pub problems: usize,
}

/// Lists every difference of a company with its size and its reason.
#[must_use]
pub fn report(company: &str, result: &Comparison, explanations: &Explanations) -> Report {
    let mut open = String::new();
    let mut explained = String::new();
    let mut settled = String::new();
    let mut problems = 0;
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for difference in &result.differences {
        let line = describe(difference);
        let found: Vec<usize> = explanations
            .explanations
            .iter()
            .enumerate()
            .filter(|(_, explanation)| explanation.covers(company, difference))
            .map(|(position, _)| position)
            .collect();
        used.extend(&found);
        if let Some(position) = found.first() {
            let explanation = &explanations.explanations[*position];
            explained.push_str(&format!(
                "    {line}\n      {} {}\n",
                explanation.reason, explanation.filing
            ));
        } else if difference.settled {
            settled.push_str(&format!("    {line}\n"));
        } else {
            problems += 1;
            open.push_str(&format!("    {line}\n"));
        }
    }
    let mut unused = String::new();
    for (position, explanation) in explanations.explanations.iter().enumerate() {
        if explanation.company == company && !used.contains(&position) {
            problems += 1;
            unused.push_str(&format!(
                "    {:?} {} {}\n",
                explanation.check,
                explanation.items.join(", "),
                explanation.periods.join(", ")
            ));
        }
    }
    let apart: String = result
        .apart
        .iter()
        .map(|difference| format!("    {}\n", describe(difference)))
        .collect();
    let mut text = format!("{company}\n");
    for (what, count) in &result.counts {
        // Writing to a string cannot fail.
        let _ = writeln!(text, "  {count:>7} {what}");
    }
    for (title, list) in [
        ("without a reason", open),
        ("reasons that no difference needs", unused),
        ("with a reason", explained),
        ("settled by the filings", settled),
        (
            "stated differently in the other reports of the company",
            apart,
        ),
    ] {
        if !list.is_empty() {
            let _ = write!(text, "  {title}\n{list}");
        }
    }
    Report { text, problems }
}

fn describe(difference: &Difference) -> String {
    format!(
        "{:?} {} {}: {} and {}, difference {} ({})",
        difference.check,
        difference.item,
        difference.period,
        difference.ours.normalize(),
        difference.other.normalize(),
        difference.size().normalize(),
        difference.note
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use fg_data::rules::{read_companies, read_rules};

    use super::*;

    fn difference(period: &str, ours: i64, settled: bool) -> Difference {
        Difference {
            check: Check::Quarters,
            item: "revenue".to_owned(),
            period: period.to_owned(),
            ours: Decimal::from(ours),
            other: Decimal::from(100),
            note: "sum of the quarters".to_owned(),
            settled,
        }
    }

    fn explanations(periods: &[&str]) -> Explanations {
        Explanations {
            explanations: vec![Explanation {
                company: "one".to_owned(),
                check: Check::Quarters,
                items: vec!["revenue".to_owned()],
                periods: periods.iter().map(|&period| period.to_owned()).collect(),
                largest: Decimal::from(10),
                reason: "The company sold a business.".to_owned(),
                filing: "https://example.com".to_owned(),
            }],
        }
    }

    fn comparison(differences: Vec<Difference>) -> Comparison {
        Comparison {
            differences,
            ..Comparison::default()
        }
    }

    #[test]
    fn a_difference_needs_a_reason_for_its_period_and_size() {
        let result = comparison(vec![
            difference("2023", 110, false),
            difference("2024", 90, false),
            difference("2025", 111, false),
        ]);
        let report = report("one", &result, &explanations(&["2023", "2025"]));
        assert_eq!(report.problems, 2, "{}", report.text);
        assert!(report.text.contains("The company sold a business."));
    }

    #[test]
    fn the_reasons_of_the_repository_name_a_filing() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let list: Explanations =
            read_rules(&folder.join("differences.toml")).expect("valid reasons");
        let companies = read_companies(&folder.join("companies.toml")).expect("valid companies");
        for explanation in &list.explanations {
            let company = companies
                .companies
                .iter()
                .find(|company| company.id == explanation.company);
            let Some(company) = company else {
                panic!("{explanation:?}");
            };
            // A Mexican company also sends annual reports to the SEC.
            let regulators = [
                Some("https://www.sec.gov/Archives/edgar/data/"),
                company
                    .cnbv
                    .as_ref()
                    .map(|_| "https://stivconsultasexternas.cnbv.gob.mx/Detalle.aspx?enc="),
            ];
            assert!(!explanation.reason.is_empty(), "{explanation:?}");
            assert!(
                regulators
                    .into_iter()
                    .flatten()
                    .any(|regulator| explanation.filing.starts_with(regulator)),
                "{explanation:?}"
            );
        }
    }

    #[test]
    fn a_settled_difference_needs_none() {
        let result = comparison(vec![difference("2023", 110, true)]);
        assert_eq!(report("two", &result, &explanations(&["2023"])).problems, 0);
    }

    #[test]
    fn a_reason_that_nothing_needs_is_a_problem() {
        let report = report("one", &comparison(Vec::new()), &explanations(&["2023"]));
        assert_eq!(report.problems, 1);
    }
}
