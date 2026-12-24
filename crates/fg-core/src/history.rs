//! What each filing of a company says about the same number.

use std::cmp::Reverse;
use std::collections::HashMap;

use rust_decimal::Decimal;

use crate::fact::{Fact, Line, Statement};
use crate::figure::Figure;
use crate::labels::Labels;
use crate::period::Period;
use crate::reading::rounding;

/// What makes two facts the same number: the tag, the part of the company, the unit and the days.
#[derive(PartialEq, Eq, Hash)]
struct Subject<'a> {
    taxonomy: &'a str,
    tag: &'a str,
    dimensions: &'a str,
    unit: Option<&'a str>,
    period: Period,
}

impl<'a> Subject<'a> {
    fn of(fact: &'a Fact) -> Self {
        Self {
            taxonomy: taxonomy(&fact.namespace),
            tag: &fact.tag,
            dimensions: &fact.dimensions,
            unit: fact.unit.as_deref(),
            period: Period::of(fact),
        }
    }
}

/// The numbers of all filings of a company, by what they are about.
pub(crate) struct History<'a> {
    facts: HashMap<Subject<'a>, Vec<&'a Fact>>,
    labels: Labels<'a>,
}

impl<'a> History<'a> {
    pub fn new(facts: &'a [Fact], lines: &'a [Line]) -> Self {
        let mut by_subject: HashMap<_, Vec<_>> = HashMap::new();
        for fact in facts.iter().filter(|fact| fact.value.is_some()) {
            by_subject.entry(Subject::of(fact)).or_default().push(fact);
        }
        Self {
            facts: by_subject,
            labels: Labels::new(lines),
        }
    }

    /// Lists the other values that filings gave for the number of a line, with the oldest first. Rounding
    /// does not make another value. They have the sign of the line, so that one can compare them. A note can use the same tag for
    /// something else, so only the numbers in the statement of the other filings count.
    pub fn others(&self, shown: &Fact, line: &Line, statement: Statement) -> Vec<Figure> {
        let mut same: Vec<&Fact> = self
            .facts
            .get(&Subject::of(shown))
            .map(|facts| facts.iter().copied())
            .into_iter()
            .flatten()
            .filter(|fact| fact.statement == Some(statement))
            .filter(|fact| fact.filing.accession != shown.filing.accession)
            .collect();
        // Only one number of each filing counts, the most precise one.
        same.sort_by_key(|fact| {
            (
                fact.filing.filed,
                &fact.filing.accession,
                Reverse(digits(fact)),
            )
        });
        same.dedup_by_key(|fact| &fact.filing.accession);
        let mut known: Vec<&Fact> = vec![shown];
        let mut others = Vec::new();
        for fact in same {
            if known.iter().all(|other| differ(fact, other)) {
                known.push(fact);
                let label = self.labels.of(fact, statement);
                others.extend(Figure::reported(fact, line.negated, label));
            }
        }
        others
    }
}

/// Returns a namespace without its date. Each year has its own, such as `http://fasb.org/us-gaap/2025`.
fn taxonomy(namespace: &str) -> &str {
    namespace
        .rsplit_once('/')
        .filter(|(_, last)| last.starts_with(|first: char| first.is_ascii_digit()))
        .map_or(namespace, |(family, _)| family)
}

/// The digits that a fact is exact to. A fact without them is exact.
pub(crate) fn digits(fact: &Fact) -> i32 {
    fact.decimals.unwrap_or(i32::MAX)
}

fn differ(one: &Fact, other: &Fact) -> bool {
    let step = rounding(one.decimals).max(rounding(other.decimals));
    let value = |fact: &Fact| fact.value.unwrap_or(Decimal::ZERO);
    (value(one) - value(other)).abs() > step
}
