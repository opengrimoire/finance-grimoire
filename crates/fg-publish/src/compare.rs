//! Compares our numbers with the ones that the SEC read from the same filings, and with each other.

use std::collections::{BTreeMap, BTreeSet};

use fg_core::fact::{Fact, Statement};
use fg_core::figure::{Figure, Given, Missing};
use fg_core::measures::{Kind, Quantity};
use fg_core::period::Period;
use fg_core::standard::{Span, Standardized};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::source::Source;
use crate::table::name;

/// End of a unit that counts by share.
const PER_SHARE: &str = "/shares";
/// The SEC rounds the numbers of its service to so many decimals.
const SERVICE_DECIMALS: u32 = 6;
/// Shares with other rights take a small part of the income, so earnings per share can differ by a cent.
const CENT: Decimal = Decimal::from_parts(1, 0, 0, false, 2);
/// A number that is divided by a split has more decimals than we keep.
const SPLIT_ROUNDING: Decimal = Decimal::from_parts(1, 0, 0, false, 6);
/// A statement in millions is rounded to this many zeros at most.
const MOST_ZEROS: i32 = 6;
/// Part of the earnings per share that rounded shares can change.
const SHARE_TOLERANCE: Decimal = Decimal::from_parts(1, 0, 0, false, 2);
/// The quarters of an amount for each share may differ from the year by this part of all numbers together.
const PER_SHARE_SLACK: Decimal = Decimal::from_parts(5, 0, 0, false, 2);

/// What a comparison looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    /// A number of a filing against the same number of the SEC.
    Raw,
    /// A shown number against the newest one of the SEC for the same tag and period.
    Newest,
    /// Lines of one statement that must add up.
    Identity,
    /// The four quarters against the year.
    Quarters,
}

/// Two numbers that should be equal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// What was compared.
    pub check: Check,
    /// Measure, or tag for a raw number.
    pub item: String,
    /// Name of the column, or filing for a raw number.
    pub period: String,
    /// Our number.
    pub ours: Decimal,
    /// The other number.
    pub other: Decimal,
    /// A short explanation of the other number.
    pub note: String,
    /// The program can tell why both are right.
    pub settled: bool,
}

impl Difference {
    /// Returns how far the two numbers are from each other.
    #[must_use]
    pub fn size(&self) -> Decimal {
        (self.ours - self.other).abs()
    }
}

/// The result for one company.
#[derive(Debug, Default)]
pub struct Comparison {
    /// How many times each comparison was made or skipped, by its description.
    pub counts: BTreeMap<&'static str, usize>,
    /// Everything that is not equal.
    pub differences: Vec<Difference>,
}

impl Comparison {
    fn count(&mut self, what: &'static str) {
        *self.counts.entry(what).or_default() += 1;
    }
}

/// Identifies a number in the service of the SEC, which has no dimensions.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    accession: String,
    concept: Concept,
    period: Period,
}

/// What a number is, in any version of its taxonomy.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Concept {
    taxonomy: String,
    tag: String,
    unit: String,
}

impl Concept {
    fn new(namespace: &str, tag: &str, unit: &str) -> Self {
        // For example `http://fasb.org/us-gaap/2025`. The service has only the name in the middle.
        let taxonomy = namespace.rsplit('/').nth(1).unwrap_or(namespace);
        Self {
            taxonomy: taxonomy.to_owned(),
            tag: tag.to_owned(),
            // The service leaves out who defined the unit.
            unit: unit.rsplit(':').next().unwrap_or(unit).to_owned(),
        }
    }
}

impl Key {
    fn of(fact: &Fact) -> Option<Self> {
        Some(Self {
            accession: fact.filing.accession.clone(),
            concept: Concept::new(&fact.namespace, &fact.tag, fact.unit.as_deref()?),
            period: service_period(Period::of(fact)),
        })
    }
}

/// The service gives one day as a moment.
fn service_period(period: Period) -> Period {
    if period.start == Some(period.end) {
        period.closing()
    } else {
        period
    }
}

/// Compares everything of one company. `reference` has the numbers that the SEC read.
#[must_use]
pub fn compare(source: &Source, reference: &[Fact]) -> Comparison {
    let mut result = Comparison::default();
    raw(source, reference, &mut result);
    let standardizer = source.standardizer();
    let mut standardized = standardizer.known_at(None);
    standardized
        .columns
        .retain(|column| column.year >= source.first_fiscal_year);
    newest(source, reference, &standardized, &mut result);
    identities(source, &standardized, &mut result);
    let history: Vec<Standardized> = standardizer
        .dates()
        .into_iter()
        .map(|day| standardizer.known_at(Some(day)))
        .collect();
    quarters(source, &standardized, &history, &mut result);
    result
}

fn raw(source: &Source, reference: &[Fact], result: &mut Comparison) {
    let mut theirs: BTreeMap<Key, BTreeSet<Decimal>> = BTreeMap::new();
    let mut taxonomies = BTreeSet::new();
    let mut filings = BTreeSet::new();
    for fact in reference {
        if let (Some(key), Some(value)) = (Key::of(fact), fact.value) {
            taxonomies.insert(key.concept.taxonomy.clone());
            filings.insert(key.accession.clone());
            theirs.entry(key).or_default().insert(value);
        }
    }
    let mut ours: BTreeMap<Key, Vec<&Fact>> = BTreeMap::new();
    let mut parts: BTreeMap<Key, BTreeSet<Decimal>> = BTreeMap::new();
    for fact in &source.facts {
        let (Some(key), Some(value)) = (
            Key::of(fact).filter(|key| taxonomies.contains(&key.concept.taxonomy)),
            fact.value,
        ) else {
            continue;
        };
        if fact.dimensions.is_empty() {
            ours.entry(key).or_default().push(fact);
        } else {
            parts.entry(key).or_default().insert(value);
        }
    }
    for (key, facts) in &ours {
        if !filings.contains(&key.accession) {
            result.count("raw: filing that the service of the SEC does not have");
            continue;
        }
        // A note can repeat a number with less precision. The service keeps the most exact one.
        let best = facts
            .iter()
            .map(|fact| fact.decimals.unwrap_or(i32::MAX))
            .max();
        let exact: BTreeSet<Decimal> = facts
            .iter()
            .filter(|fact| Some(fact.decimals.unwrap_or(i32::MAX)) == best)
            .filter_map(|fact| fact.value)
            .collect();
        let other = theirs.remove(key).unwrap_or_default();
        if !exact.is_disjoint(&other) {
            result.count(if exact.len() == 1 {
                "raw: equal"
            } else {
                "raw: equal to one of the numbers that the filing gives"
            });
        } else if exact
            .iter()
            .any(|value| other.contains(&value.round_dp(SERVICE_DECIMALS)))
        {
            result.count("raw: equal after the rounding of the service");
        } else {
            result.differences.push(Difference {
                check: Check::Raw,
                item: key.concept.tag.clone(),
                period: key.accession.clone(),
                ours: exact.first().copied().unwrap_or_default(),
                other: other.first().copied().unwrap_or_default(),
                note: format!("{:?}, {} values of the SEC", key.period, other.len()),
                settled: false,
            });
        }
    }
    for (key, values) in theirs {
        let mut by_share = key.clone();
        by_share.concept.unit.push_str(PER_SHARE);
        let known = |ours: &BTreeSet<Decimal>| !ours.is_disjoint(&values);
        let repeated = ours
            .get(&by_share)
            .is_some_and(|facts| known(&facts.iter().filter_map(|fact| fact.value).collect()));
        if repeated {
            result.count("raw: the service repeats a number by share with a second unit");
            continue;
        }
        if parts.get(&key).is_some_and(known) {
            result.count("raw: equal, but the service leaves out the dimension");
            continue;
        }
        result.differences.push(Difference {
            check: Check::Raw,
            item: key.concept.tag,
            period: key.accession,
            ours: Decimal::ZERO,
            other: values.first().copied().unwrap_or_default(),
            note: format!("{:?}, we do not have it", key.period),
            settled: false,
        });
    }
}

/// Lists the reported numbers that a figure comes from.
fn leaves(figure: &Figure) -> Vec<&Figure> {
    match figure {
        Figure::Reported { .. } => vec![figure],
        Figure::Calculated { inputs, .. } => inputs.iter().flat_map(leaves).collect(),
        _ => Vec::new(),
    }
}

/// Returns how much rounding can change a figure.
fn slack(figure: &Figure) -> Decimal {
    leaves(figure)
        .into_iter()
        .map(|leaf| match leaf {
            Figure::Reported {
                value, decimals, ..
            } => rounding(*value, *decimals),
            _ => Decimal::ZERO,
        })
        .sum()
}

/// Returns half of the last digit of a number. Some filings promise more digits than they give, so zeros
/// at the end also count as rounding.
fn rounding(value: Decimal, decimals: Option<i32>) -> Decimal {
    let zeros = (0..=MOST_ZEROS)
        .take_while(|zeros| !value.is_zero() && (value / power_of_ten(*zeros)).is_integer())
        .last()
        .unwrap_or(0);
    let promised = decimals.map_or(Decimal::ZERO, half_unit);
    if zeros == 0 {
        promised
    } else {
        promised.max(half_unit(-zeros))
    }
}

fn power_of_ten(zeros: i32) -> Decimal {
    half_unit(-zeros) * Decimal::TWO
}

fn half_unit(decimals: i32) -> Decimal {
    let half = Decimal::new(5, 1);
    let ten = Decimal::TEN;
    (0..decimals.unsigned_abs()).fold(
        half,
        |unit, _| {
            if decimals < 0 { unit * ten } else { unit / ten }
        },
    )
}

/// Lists the concepts that a figure comes from.
fn concepts(figure: &Figure) -> BTreeSet<Concept> {
    leaves(figure)
        .into_iter()
        .filter_map(|leaf| match leaf {
            Figure::Reported { unit, source, .. } => {
                Some(Concept::new(&source.namespace, &source.tag, unit))
            }
            _ => None,
        })
        .collect()
}

/// Returns the day of the newest filing that a figure comes from.
fn newest_filing(figure: &Figure) -> Option<Date> {
    leaves(figure)
        .into_iter()
        .filter_map(|leaf| match leaf {
            Figure::Reported { source, .. } => Some(source.filing.filed),
            _ => None,
        })
        .max()
}

/// Our numbers of the whole company, to find the statement of a number that the SEC has.
struct Whole<'a>(BTreeMap<Key, Vec<&'a Fact>>);

impl<'a> Whole<'a> {
    fn new(facts: &'a [Fact]) -> Self {
        let mut whole: BTreeMap<Key, Vec<&Fact>> = BTreeMap::new();
        for fact in facts.iter().filter(|fact| fact.dimensions.is_empty()) {
            if let Some(key) = Key::of(fact) {
                whole.entry(key).or_default().push(fact);
            }
        }
        Self(whole)
    }

    /// Returns `1`, or `-1` if the figure counts the numbers of the filings with the opposite sign.
    /// Returns nothing if a number of the figure is not one of the whole company.
    fn sign(&self, figure: &Figure) -> Option<Decimal> {
        let mut opposite = false;
        let known = leaves(figure).into_iter().all(|leaf| {
            let Figure::Reported {
                value,
                unit,
                period,
                source,
                ..
            } = leaf
            else {
                return false;
            };
            let key = Key {
                accession: source.filing.accession.clone(),
                concept: Concept::new(&source.namespace, &source.tag, unit),
                period: service_period(*period),
            };
            let Some(facts) = self.0.get(&key) else {
                return false;
            };
            let shows = |number: Decimal| facts.iter().any(|fact| fact.value == Some(number));
            opposite |= !shows(*value) && shows(-*value);
            shows(*value) || shows(-*value)
        });
        known.then_some(if opposite {
            Decimal::NEGATIVE_ONE
        } else {
            Decimal::ONE
        })
    }

    /// Tells whether a filing shows a number on a statement.
    fn is_on(&self, key: &Key, statement: Statement) -> bool {
        self.0
            .get(key)
            .is_some_and(|facts| facts.iter().any(|fact| fact.statement == Some(statement)))
    }
}

/// Returns how many shares of today one share of a filing is.
fn split_factor(source: &Source, filed: Date) -> Decimal {
    source
        .splits
        .iter()
        .filter(|split| split.company == source.company && split.date > filed)
        .map(|split| split.ratio)
        .product()
}

/// Returns the correction of a number that a filing gives in another unit than it says.
fn mistaken_factor(figure: &Figure) -> Decimal {
    match figure {
        Figure::Given {
            value,
            origin: Given::MistakenUnit,
            ..
        } => *value,
        Figure::Calculated { inputs, .. } => inputs
            .iter()
            .map(mistaken_factor)
            .max()
            .unwrap_or(Decimal::ONE),
        _ => Decimal::ONE,
    }
}

/// A number of the SEC, with the day and the name of its filing.
type Entry<'a> = (Date, &'a str, Decimal);

fn newest(
    source: &Source,
    reference: &[Fact],
    standardized: &Standardized,
    result: &mut Comparison,
) {
    let whole = Whole::new(&source.facts);
    let mut known: BTreeMap<(Concept, Period), Vec<Entry>> = BTreeMap::new();
    for fact in reference {
        if let (Some(key), Some(value)) = (Key::of(fact), fact.value) {
            known.entry((key.concept, key.period)).or_default().push((
                fact.filing.filed,
                &fact.filing.accession,
                value,
            ));
        }
    }
    for column in &standardized.columns {
        if matches!(column.span, Span::LastTwelveMonths(_)) {
            continue;
        }
        for (measure, figure) in source.measures.measures.iter().zip(&column.figures) {
            let Some((value, _)) = figure.number() else {
                continue;
            };
            let mut concepts = concepts(figure);
            let Some(concept) = concepts.pop_first().filter(|_| concepts.is_empty()) else {
                result.count("newest: skipped, it has more than one tag");
                continue;
            };
            let Some(sign) = whole.sign(figure) else {
                result.count("newest: skipped, it is a part that the SEC does not list");
                continue;
            };
            let period = service_period(figure.period());
            let Some(entries) = known.get(&(concept.clone(), period)) else {
                result.count("newest: skipped, the SEC has no number for the same tag and period");
                continue;
            };
            let near = |filed: Date, other: Decimal| {
                let shares = split_factor(source, filed);
                let other = match measure.quantity {
                    Quantity::Money => other,
                    Quantity::Shares => other * shares,
                    Quantity::PerShare => other / shares,
                };
                let tolerance = slack(figure) + rounding(other, None) + SPLIT_ROUNDING;
                (value - sign * other).abs() <= tolerance
                    || (value - sign * other * mistaken_factor(figure)).abs() <= tolerance
            };
            // A filing can give a number twice, for example in the statement and rounded in a text.
            let day = entries.iter().map(|(filed, ..)| *filed).max();
            let last = entries
                .iter()
                .filter(|(filed, ..)| Some(*filed) == day)
                .max_by_key(|(filed, _, other)| near(*filed, *other));
            match last {
                Some((filed, _, other)) if near(*filed, *other) => result.count("newest: equal"),
                Some((filed, accession, other)) => {
                    let key = Key {
                        accession: (*accession).to_owned(),
                        concept,
                        period,
                    };
                    let agrees = entries.iter().any(|(filed, _, other)| near(*filed, *other));
                    let reason = if newest_filing(figure).is_some_and(|ours| ours > *filed) {
                        Some("our number comes from a newer filing")
                    } else if agrees && !whole.is_on(&key, measure.statement) {
                        Some("a note restates it, but no statement does")
                    } else {
                        None
                    };
                    result.differences.push(Difference {
                        check: Check::Newest,
                        item: measure.id.clone(),
                        period: name(column),
                        ours: value,
                        other: sign * other,
                        note: format!(
                            "{accession} of {filed}, {}",
                            reason.unwrap_or("without a known reason")
                        ),
                        settled: reason.is_some(),
                    });
                }
                None => {}
            }
        }
    }
}

/// Lines that add up to another line.
struct Identity {
    total: &'static str,
    plus: &'static [&'static str],
    minus: &'static [&'static str],
    /// These may be missing.
    optional: &'static [&'static str],
}

const IDENTITIES: [Identity; 11] = [
    Identity {
        total: "gross_profit",
        plus: &["revenue"],
        minus: &["cost_of_revenue"],
        optional: &[],
    },
    Identity {
        total: "operating_income",
        plus: &["gross_profit"],
        minus: &[
            "research_and_development",
            "selling_general_and_administrative",
            "other_operating_expenses",
        ],
        optional: &[
            "research_and_development",
            "selling_general_and_administrative",
        ],
    },
    Identity {
        total: "income_from_continuing_operations",
        plus: &["income_before_tax", "other_income_after_tax"],
        minus: &["income_tax"],
        optional: &["other_income_after_tax"],
    },
    Identity {
        total: "net_income",
        plus: &[
            "income_from_continuing_operations",
            "income_from_discontinued_operations",
        ],
        minus: &[],
        optional: &["income_from_discontinued_operations"],
    },
    Identity {
        total: "net_income_to_parent",
        plus: &["net_income"],
        minus: &["income_of_minority_owners"],
        optional: &["income_of_minority_owners"],
    },
    Identity {
        total: "net_income_to_common",
        plus: &["net_income_to_parent"],
        minus: &["preferred_dividends"],
        optional: &["preferred_dividends"],
    },
    Identity {
        total: "assets",
        plus: &["liabilities_and_equity"],
        minus: &[],
        optional: &[],
    },
    Identity {
        total: "liabilities_and_equity",
        plus: &["liabilities", "temporary_equity", "total_equity"],
        minus: &[],
        optional: &["temporary_equity"],
    },
    Identity {
        total: "total_equity",
        plus: &["equity_of_parent", "equity_of_minority_owners"],
        minus: &[],
        optional: &["equity_of_minority_owners"],
    },
    Identity {
        total: "change_in_cash",
        plus: &[
            "operating_cash_flow",
            "investing_cash_flow",
            "financing_cash_flow",
            "exchange_effect",
        ],
        minus: &[],
        optional: &["exchange_effect"],
    },
    Identity {
        total: "current_assets",
        plus: &[
            "cash",
            "short_term_investments",
            "receivables",
            "inventories",
            "other_current_assets",
        ],
        minus: &[],
        optional: &["short_term_investments", "receivables", "inventories"],
    },
];

fn identities(source: &Source, standardized: &Standardized, result: &mut Comparison) {
    let position: BTreeMap<&str, usize> = source
        .measures
        .measures
        .iter()
        .enumerate()
        .map(|(position, measure)| (measure.id.as_str(), position))
        .collect();
    for column in &standardized.columns {
        let find = |id: &str| position.get(id).map(|position| &column.figures[*position]);
        for identity in &IDENTITIES {
            let Some(total) = find(identity.total) else {
                continue;
            };
            let parts: Vec<(&str, bool)> = (identity.plus.iter().map(|id| (*id, false)))
                .chain(identity.minus.iter().map(|id| (*id, true)))
                .collect();
            let missing = parts.iter().any(|(id, _)| match find(id) {
                Some(Figure::Missing {
                    reason: Missing::NotReported,
                    ..
                }) => !identity.optional.contains(id),
                Some(Figure::Missing { .. }) | None => true,
                Some(figure) => figure.number().is_none() && !identity.optional.contains(id),
            });
            let Some((value, _)) = total.number().filter(|_| !missing) else {
                result.count("identity: skipped, a line is missing");
                continue;
            };
            let mut sum = Decimal::ZERO;
            let mut tolerance = slack(total);
            for (id, minus) in parts {
                if let Some((figure, (part, _))) =
                    find(id).and_then(|figure| Some((figure, figure.number()?)))
                {
                    sum += if minus { -part } else { part };
                    tolerance += slack(figure);
                }
            }
            if (sum - value).abs() <= tolerance {
                result.count("identity: equal");
            } else {
                result.differences.push(Difference {
                    check: Check::Identity,
                    item: identity.total.to_owned(),
                    period: name(column),
                    ours: value,
                    other: sum,
                    note: "sum of its lines".to_owned(),
                    settled: false,
                });
            }
        }
        for (earnings, shares) in [
            ("earnings_per_share", "average_shares"),
            ("diluted_earnings_per_share", "diluted_average_shares"),
        ] {
            let number = |id| find(id).and_then(Figure::number).map(|(value, _)| value);
            let (Some(value), Some(shares), Some(income)) = (
                number(earnings),
                number(shares).filter(|shares| !shares.is_zero()),
                number("net_income_to_common"),
            ) else {
                result.count("identity: skipped, a line is missing");
                continue;
            };
            let other = income / shares;
            if (value - other).abs() <= CENT + other.abs() * SHARE_TOLERANCE {
                result.count("identity: equal");
            } else {
                result.differences.push(Difference {
                    check: Check::Identity,
                    item: earnings.to_owned(),
                    period: name(column),
                    ours: value,
                    other: other.round_dp(3),
                    note: "income divided by shares".to_owned(),
                    settled: false,
                });
            }
        }
    }
}

/// A measure in a fiscal year and in its four quarters.
struct FiscalYear<'a> {
    value: Decimal,
    sum: Decimal,
    figures: Vec<&'a Figure>,
}

impl<'a> FiscalYear<'a> {
    fn of(standardized: &'a Standardized, year: i16, position: usize) -> Option<Self> {
        let find = |span| {
            standardized
                .columns
                .iter()
                .find(|column| column.year == year && column.span == span)
                .map(|column| &column.figures[position])
        };
        let whole = find(Span::Year)?;
        let mut figures = Vec::new();
        let mut sum = Decimal::ZERO;
        for quarter in 1..=4 {
            let figure = find(Span::Quarter(quarter))?;
            sum += figure.number()?.0;
            figures.push(figure);
        }
        figures.push(whole);
        Some(Self {
            value: whole.number()?.0,
            sum,
            figures,
        })
    }

    fn adds_up(&self) -> bool {
        let tolerance: Decimal = self.figures.iter().map(|figure| slack(figure)).sum();
        (self.value - self.sum).abs() <= tolerance
    }

    /// Tells whether the quarters are close to the year. This finds a number of the wrong period.
    fn nearly_adds_up(&self) -> bool {
        let quarters = self.figures.iter().filter_map(|figure| figure.number());
        let size: Decimal = quarters.map(|(value, _)| value.abs()).sum();
        (self.value - self.sum).abs() <= size * PER_SHARE_SLACK
    }

    fn concepts(&self) -> Vec<BTreeSet<Concept>> {
        self.figures.iter().map(|figure| concepts(figure)).collect()
    }
}

fn quarters(
    source: &Source,
    standardized: &Standardized,
    history: &[Standardized],
    result: &mut Comparison,
) {
    for column in &standardized.columns {
        if column.span != Span::Year {
            continue;
        }
        for (position, measure) in source.measures.measures.iter().enumerate() {
            // The number of shares changes in a year, so amounts for each share only add up roughly.
            let rough = match (measure.kind, measure.quantity) {
                (Kind::Flow, Quantity::Money) => false,
                (Kind::Average, Quantity::PerShare) => true,
                _ => continue,
            };
            if measure.formula.as_ref().is_some_and(|formula| formula.rest) {
                result.count("quarters: skipped, it follows from the other lines");
                continue;
            }
            let Some(year) = FiscalYear::of(standardized, column.year, position) else {
                result.count("quarters: skipped, a period is missing");
                continue;
            };
            if year.adds_up() || (rough && year.nearly_adds_up()) {
                result.count("quarters: equal");
                continue;
            }
            // They added up before a later filing restated only some of them, with the same lines.
            let restated = history.iter().any(|known| {
                FiscalYear::of(known, column.year, position)
                    .is_some_and(|older| older.adds_up() && older.concepts() == year.concepts())
            });
            result.differences.push(Difference {
                check: Check::Quarters,
                item: measure.id.clone(),
                period: name(column),
                ours: year.value,
                other: year.sum,
                note: if restated {
                    "a later filing restates only some of the periods"
                } else {
                    "sum of the quarters"
                }
                .to_owned(),
                settled: restated,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use fg_core::calendar::Calendar;
    use fg_core::fact::{FilingKey, Line, Place, PlaceKind};
    use fg_core::market::Market;
    use fg_core::measures::{AccountingStandard, Alternative, Measure, Measures, Origin, Term};
    use jiff::civil::date;

    use super::*;

    /// The accounting standard of the made-up filing.
    const STANDARD: &str = "us-gaap";
    const ASSETS: &str = "Assets";
    const TOTAL: &str = "LiabilitiesAndStockholdersEquity";

    fn fact(tag: &str, value: i64, unit: &str, dimensions: &str) -> Fact {
        Fact {
            filing: FilingKey {
                source: fg_core::fact::Source::Sec,
                cik: Some(1),
                accession: "one".to_owned(),
                form: "10-K".to_owned(),
                filed: date(2021, 2, 1),
            },
            standard: STANDARD.to_owned(),
            namespace: "http://fasb.org/us-gaap/2020".to_owned(),
            tag: tag.to_owned(),
            dimensions: dimensions.to_owned(),
            unit: Some(unit.to_owned()),
            period_start: None,
            period_end: date(2020, 12, 31),
            value: Some(Decimal::from(value)),
            text: None,
            decimals: Some(0),
            scale: 0,
            statement: Some(Statement::Balance),
            place: Place {
                kind: PlaceKind::Statement,
                accession: "one".to_owned(),
                document: "report.htm".to_owned(),
                anchor: None,
            },
        }
    }

    /// The same number as the service of the SEC gives it.
    fn served(tag: &str, value: i64, unit: &str) -> Fact {
        Fact {
            namespace: "us-gaap".to_owned(),
            statement: None,
            ..fact(tag, value, unit, "")
        }
    }

    fn source(facts: Vec<Fact>) -> Source {
        let measure = |id: &str, tag: &str| Measure {
            id: id.to_owned(),
            statement: Statement::Balance,
            also_in: None,
            kind: Kind::Balance,
            quantity: Quantity::Money,
            tags: BTreeMap::from([(
                STANDARD.to_owned(),
                vec![Alternative(vec![Term {
                    tag: tag.to_owned(),
                    also: Vec::new(),
                    minus: false,
                    either_sign: false,
                    optional: false,
                    origin: Origin::Face,
                    dimensions: String::new(),
                    since: None,
                    filed_before: None,
                }])],
            )]),
            none_when_absent: false,
            formula: None,
        };
        let lines = (0..)
            .zip(&facts)
            .map(|(position, fact)| Line {
                filing: fact.filing.clone(),
                role: "balance".to_owned(),
                title: "Balance".to_owned(),
                statement: fact.statement,
                position,
                depth: 0,
                namespace: fact.namespace.clone(),
                tag: fact.tag.clone(),
                label: fact.tag.clone(),
                heading: false,
                negated: false,
                total: false,
            })
            .collect();
        Source {
            market: Market::new(&[], "acme", &[], &[], &[]),
            company: "acme".to_owned(),
            measures: Measures {
                version: 1,
                standards: vec![AccountingStandard {
                    id: STANDARD.to_owned(),
                    namespaces: vec!["/us-gaap/".to_owned()],
                }],
                measures: vec![
                    measure("assets", ASSETS),
                    measure("liabilities_and_equity", TOTAL),
                ],
                exceptions: Vec::new(),
            },
            first_fiscal_year: 2020,
            facts,
            lines,
            splits: Vec::new(),
            calendar: Calendar { year_end_month: 12 },
        }
    }

    fn found(result: &Comparison) -> Vec<(Check, &str, Decimal)> {
        result
            .differences
            .iter()
            .map(|difference| (difference.check, &*difference.item, difference.size()))
            .collect()
    }

    #[test]
    fn equal_numbers_leave_nothing_to_explain() {
        let source = source(vec![
            fact(ASSETS, 101, "USD", ""),
            fact(TOTAL, 101, "USD", ""),
        ]);
        let reference = [served(ASSETS, 101, "USD"), served(TOTAL, 101, "USD")];
        let result = compare(&source, &reference);
        assert_eq!(found(&result), []);
        assert_eq!(result.counts.get("raw: equal"), Some(&2));
        assert_eq!(result.counts.get("newest: equal"), Some(&4));
        assert_eq!(result.counts.get("identity: equal"), Some(&3));
    }

    #[test]
    fn a_wrong_number_is_found_by_each_comparison() {
        let source = source(vec![
            fact(ASSETS, 111, "USD", ""),
            fact(TOTAL, 101, "USD", ""),
        ]);
        let reference = [served(ASSETS, 101, "USD"), served(TOTAL, 101, "USD")];
        let ten = Decimal::TEN;
        // The balance of a year is also the one of its last quarter and of the last 12 months.
        assert_eq!(
            found(&compare(&source, &reference)),
            [
                (Check::Raw, ASSETS, ten),
                (Check::Newest, "assets", ten),
                (Check::Newest, "assets", ten),
                (Check::Identity, "assets", ten),
                (Check::Identity, "assets", ten),
                (Check::Identity, "assets", ten),
            ]
        );
    }

    #[test]
    fn a_number_that_only_the_sec_has_is_found() {
        let facts = vec![
            fact(ASSETS, 101, "USD", ""),
            fact("Price", 3, "USD/shares", ""),
        ];
        let reference = [
            served(ASSETS, 101, "USD"),
            served("Price", 3, "USD/shares"),
            served("Price", 3, "USD"),
            served("Goodwill", 7, "USD"),
        ];
        let result = compare(&source(facts), &reference);
        // The service repeats a price without its shares, which is not a missing number.
        assert_eq!(found(&result), [(Check::Raw, "Goodwill", Decimal::from(7))]);
    }

    #[test]
    fn a_dimension_that_the_service_leaves_out_is_no_difference() {
        let facts = vec![
            fact(ASSETS, 101, "USD", ""),
            fact("Backlog", 60, "USD", "Axis=Member"),
        ];
        let reference = [served(ASSETS, 101, "USD"), served("Backlog", 60, "USD")];
        assert_eq!(found(&compare(&source(facts), &reference)), []);
    }
}
