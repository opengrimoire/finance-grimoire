//! What each filing of a company says about the same number.

use std::cmp::Reverse;
use std::collections::HashMap;

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::fact::{Fact, Line, Statement};
use crate::figure::Figure;
use crate::labels::Labels;
use crate::period::Period;
use crate::reading::rounding;
use crate::split::Split;

/// Unit of a number of shares.
const SHARES: &str = "shares";
/// End of the unit of an amount for each share.
const PER_SHARE: &str = "/shares";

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
    splits: Vec<&'a Split>,
}

impl<'a> History<'a> {
    pub fn new(splits: Vec<&'a Split>, facts: &'a [Fact], lines: &'a [Line]) -> Self {
        let mut by_subject: HashMap<_, Vec<_>> = HashMap::new();
        for fact in facts.iter().filter(|fact| fact.value.is_some()) {
            by_subject.entry(Subject::of(fact)).or_default().push(fact);
        }
        Self {
            facts: by_subject,
            labels: Labels::new(lines),
            splits,
        }
    }

    /// Lists the other values that filings gave for the number of a line, with the oldest first. A difference
    /// that rounding or a split explains does not make another value. They have the sign of the line, so that
    /// one can compare them. A note can use the same tag for something else, so only the numbers in the
    /// statement of the other filings count.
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
            if known.iter().all(|other| self.differ(fact, other)) {
                known.push(fact);
                let label = self.labels.of(fact, statement);
                others.extend(Figure::reported(fact, line.negated, label));
            }
        }
        others
    }

    fn differ(&self, one: &Fact, other: &Fact) -> bool {
        let (one, other) = (self.today(one), self.today(other));
        (one.0 - other.0).abs() > one.1.max(other.1)
    }

    /// Returns a value and its rounding for the shares of today.
    fn today(&self, fact: &Fact) -> (Decimal, Decimal) {
        let ratio = ratio_since(&self.splits, fact.filing.filed);
        let factor = match fact.unit.as_deref() {
            Some(SHARES) => ratio,
            Some(unit) if unit.ends_with(PER_SHARE) => Decimal::ONE / ratio,
            _ => Decimal::ONE,
        };
        (
            fact.value.unwrap_or(Decimal::ZERO) * factor,
            rounding(fact.decimals) * factor,
        )
    }
}

/// Returns how many shares one share of a day became.
fn ratio_since(splits: &[&Split], day: Date) -> Decimal {
    splits
        .iter()
        .filter(|split| split.date > day)
        .fold(Decimal::ONE, |all, split| all * split.ratio)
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
