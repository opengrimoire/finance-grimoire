//! Compares our numbers with the ones that the SEC read from the same filings or from other reports of the company,
//! and with each other.

use std::collections::{BTreeMap, BTreeSet};

use fg_core::fact::{Fact, Statement};
use fg_core::figure::{Figure, Given, Missing};
use fg_core::measures::{Kind, Quantity};
use fg_core::period::Period;
use fg_core::standard::{Column, Span, Standardized};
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
/// A report in millions adds numbers that it rounded, so a total can differ by one of its last digit.
const ROUNDED_SUM: Decimal = Decimal::TWO;
/// Two numbers of opposite signs are the same number with a wrong sign if their sizes differ by less than this part.
const SAME_SIZE: Decimal = Decimal::from_parts(1, 0, 0, false, 2);
/// Part of the earnings per share that rounded shares can change.
const SHARE_TOLERANCE: Decimal = Decimal::from_parts(1, 0, 0, false, 2);
/// The shares at the end of a period are not its average, and shares with other rights take a part of the
/// income. Earnings per share that differ from the income for each share of the end by more than this factor
/// have another cause, for example a wrong unit.
const END_OF_PERIOD_FACTOR: Decimal = Decimal::TWO;
/// A quarter gives a share the same part of the income as its fiscal year does. The number of shares changes
/// in a year, so the earnings per share of a quarter may differ from that by this part. A larger difference
/// is a number of another period or in another unit.
const AS_IN_YEAR_TOLERANCE: Decimal = Decimal::from_parts(25, 0, 0, false, 2);
/// The line with the income that the earnings per share divide.
const INCOME_OF_SHARES: &str = "net_income_to_common";
/// The line with the number of shares at the end of a period.
const SHARES_AT_END: &str = "shares_outstanding";
/// The line with the basic earnings per share.
const BASIC_EARNINGS: &str = "earnings_per_share";
/// The line with the diluted earnings per share.
const DILUTED_EARNINGS: &str = "diluted_earnings_per_share";
/// The quarters of an amount for each share may differ from the year by this part of all numbers together.
const PER_SHARE_SLACK: Decimal = Decimal::from_parts(5, 0, 0, false, 2);
/// The filings of a fiscal year added up before a later filing changed a part of them.
const RESTATED_IN_PART: &str = "a later filing restates only some of the periods";
/// The first filings of a fiscal year already disagree with each other.
const NOT_ADDITIVE: &str =
    "the quarters of the company do not add up to its own amount since the start of the year";
/// The lines of a derived quarter come from more filings than its total, or from other ones.
const OTHER_FILINGS: &str = "the lines of this quarter come from other filings than their total";
/// Two filings disagree about a part of a fiscal year.
const TWO_VALUES: &str = "the filings give two values for a part of the year";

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
    /// The diluted earnings per share against the basic ones.
    Dilution,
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
    /// Numbers that another report of the company gives differently. Both are as their reports say.
    pub apart: Vec<Difference>,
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
        // For example `http://fasb.org/us-gaap/2025` or `http://xbrl.ifrs.org/taxonomy/2017-03-09/ifrs-full`.
        // The service has only the name, which is before or after the version.
        let is_version = |part: &&str| part.starts_with(|first: char| first.is_ascii_digit());
        let mut parts = namespace.rsplit('/');
        let taxonomy = match (parts.next(), parts.next()) {
            (Some(name), Some(version)) if is_version(&version) && !is_version(&name) => name,
            (_, Some(name)) => name,
            _ => namespace,
        };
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

/// The numbers that another reader published for the reports of a company.
#[derive(Clone, Copy, Debug)]
pub enum Reference<'a> {
    /// No other reader publishes its numbers.
    None,
    /// The other reader read the same filings as we did.
    SameFilings(&'a [Fact]),
    /// The other reader read other reports of the company, which cover some of the same periods.
    OtherFilings(&'a [Fact]),
}

/// Compares everything of one company. Without the numbers of another reader, the numbers are only compared with
/// each other.
#[must_use]
pub fn compare(source: &Source, reference: Reference<'_>) -> Comparison {
    let mut result = Comparison::default();
    if let Reference::SameFilings(reference) = reference {
        raw(source, reference, &mut result);
    }
    let standardizer = source.standardizer();
    let mut standardized = standardizer.known_at(None);
    standardized
        .columns
        .retain(|column| column.year >= source.first_fiscal_year);
    let history: Vec<Standardized> = standardizer
        .dates()
        .into_iter()
        .map(|day| standardizer.known_at(Some(day)))
        .collect();
    match reference {
        Reference::None => {}
        Reference::SameFilings(numbers) => {
            newest(source, numbers, None, &standardized, &mut result)
        }
        Reference::OtherFilings(numbers) => {
            newest(source, numbers, Some(&history), &standardized, &mut result);
        }
    }
    identities(source, &standardized, &mut result);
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
    match figure {
        Figure::Reported {
            value, decimals, ..
        } => rounding(*value, *decimals),
        Figure::Calculated { inputs, .. } => {
            let parts: Decimal = inputs.iter().map(slack).sum();
            // A corrected number has the rounding of the written one, in the unit that it should have.
            let factor = inputs.iter().find_map(correction);
            parts * factor.unwrap_or(Decimal::ONE)
        }
        _ => Decimal::ZERO,
    }
}

/// Returns the factor of a figure that corrects the unit of a number.
fn correction(figure: &Figure) -> Option<Decimal> {
    match figure {
        Figure::Given {
            value,
            origin: Given::MistakenUnit,
            ..
        } => Some(*value),
        _ => None,
    }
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

/// Lists the filings that a figure comes from.
fn filings(figure: &Figure) -> BTreeSet<&str> {
    leaves(figure)
        .into_iter()
        .filter_map(|leaf| match leaf {
            Figure::Reported { source, .. } => Some(source.filing.accession.as_str()),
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

/// Returns the correction of a number that a filing gives in another unit than it says, or 1 without one.
fn mistaken_factor(figure: &Figure) -> Decimal {
    fn find(figure: &Figure) -> Option<Decimal> {
        match figure {
            Figure::Calculated { inputs, .. } => inputs.iter().find_map(find),
            other => correction(other),
        }
    }
    find(figure).unwrap_or(Decimal::ONE)
}

/// What the comparison says when another report of the company gives another number for the same tag and period.
pub const ANOTHER_NUMBER: &str = "the other report gives another number";

/// A number of ours, with what our filings also say about its tag and period.
struct Ours<'a> {
    value: Decimal,
    /// How much rounding can change the number.
    slack: Decimal,
    /// The numbers that our filings gave before.
    earlier: Vec<Decimal>,
    /// The numbers of parts of the company.
    parts: &'a [Decimal],
}

/// What a number of ours is beside the numbers that other reports of the company give for the same tag and period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Beside {
    /// Equal, because the other report rounds more than ours, or adds rounded numbers.
    Rounded,
    /// The other report has a number that our filings gave before.
    Earlier,
    /// The difference looks like a mistake of a reading.
    Suspect(&'static str),
    /// The other report gives another number.
    Apart,
}

impl Ours<'_> {
    /// Sorts the number by the numbers of the other reports, which have our sign.
    fn beside(&self, others: &[Decimal]) -> Beside {
        let within = |ours: Decimal, other: Decimal| {
            (ours - other).abs() <= self.slack + ROUNDED_SUM * last_digit(other) + SPLIT_ROUNDING
        };
        let any = |is: &dyn Fn(Decimal) -> bool| others.iter().any(|other| is(*other));
        if any(&|other| within(self.value, other)) {
            Beside::Rounded
        } else if any(&|other| self.earlier.iter().any(|ours| within(*ours, other))) {
            Beside::Earlier
        } else if any(&|other| opposite(self.value, other, within(self.value, -other)))
            && !any(&|other| same_size(self.value, other))
        {
            Beside::Suspect("the other report has the opposite sign")
        } else if any(&|other| by_power_of_ten(self.value, other)) {
            Beside::Suspect("the other report differs by a power of ten")
        } else if any(&|other| !other.is_zero() && self.parts.contains(&other)) {
            Beside::Suspect("the other report has the number of a part of the company")
        } else {
            Beside::Apart
        }
    }
}

/// Tells whether two numbers have the same sign and nearly the same size. A report that gives our number this way
/// shows that a wrong sign in another report was corrected.
fn same_size(ours: Decimal, other: Decimal) -> bool {
    ours.is_sign_negative() == other.is_sign_negative()
        && !other.is_zero()
        && (ours - other).abs() <= ours.abs() * SAME_SIZE
}

/// Tells whether two numbers have opposite signs and nearly the same size, as a wrong sign gives them. `is_rounded`
/// says that the sizes are equal within the rounding of the other report.
fn opposite(ours: Decimal, other: Decimal, is_rounded: bool) -> bool {
    ours.is_sign_negative() != other.is_sign_negative()
        && !ours.is_zero()
        && !other.is_zero()
        && (is_rounded || same_size(ours, -other))
}

/// Returns half of the last digit that a number of another report gives.
fn last_digit(other: Decimal) -> Decimal {
    let places = other.normalize().scale();
    let places = i32::try_from(places).ok().filter(|places| *places > 0);
    rounding(other, places)
}

/// Tells whether two numbers have the same digits at another place, as a wrong unit of thousands gives them.
fn by_power_of_ten(ours: Decimal, other: Decimal) -> bool {
    !ours.is_zero()
        && !other.is_zero()
        && (1..=MOST_ZEROS).map(power_of_ten).any(|factor| {
            ours.checked_mul(factor) == Some(other) || other.checked_mul(factor) == Some(ours)
        })
}

/// Returns the numbers that our filings gave before for a measure of a column.
fn earlier(history: &[Standardized], column: &Column, position: usize) -> Vec<Decimal> {
    history
        .iter()
        .filter_map(|known| {
            let then = known
                .columns
                .iter()
                .find(|then| then.year == column.year && then.span == column.span)?;
            Some(then.figures.get(position)?.number()?.0)
        })
        .collect()
}

/// Lists the numbers of parts of the company by their concept and period, with the sign of the filing.
fn parts(facts: &[Fact]) -> BTreeMap<(Concept, Period), Vec<Decimal>> {
    let mut parts: BTreeMap<(Concept, Period), Vec<Decimal>> = BTreeMap::new();
    for fact in facts.iter().filter(|fact| !fact.dimensions.is_empty()) {
        if let (Some(key), Some(value)) = (Key::of(fact), fact.value) {
            parts
                .entry((key.concept, key.period))
                .or_default()
                .push(value);
        }
    }
    parts
}

/// A number of the SEC, with the day and the name of its filing.
type Entry<'a> = (Date, &'a str, Decimal);

fn newest(
    source: &Source,
    reference: &[Fact],
    history: Option<&[Standardized]>,
    standardized: &Standardized,
    result: &mut Comparison,
) {
    let whole = Whole::new(&source.facts);
    let parts = if history.is_some() {
        parts(&source.facts)
    } else {
        BTreeMap::new()
    };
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
        let measures = source.measures.measures.iter().zip(&column.figures);
        for (position, (measure, figure)) in measures.enumerate() {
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
            let in_our_shares = |filed: Date, other: Decimal| {
                let shares = split_factor(source, filed);
                match measure.quantity {
                    Quantity::Money => other,
                    Quantity::Shares => other * shares,
                    Quantity::PerShare => other / shares,
                }
            };
            let near = |filed: Date, other: Decimal| {
                let other = in_our_shares(filed, other);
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
                    if let Some(history) = history {
                        if agrees {
                            // Reports of another source restate a period at other moments than ours.
                            result.count("newest: equal to an earlier number of the other reports");
                            continue;
                        }
                        let others: Vec<Decimal> = entries
                            .iter()
                            .map(|(filed, _, other)| sign * in_our_shares(*filed, *other))
                            .collect();
                        let ours = Ours {
                            value,
                            slack: slack(figure),
                            earlier: earlier(history, column, position),
                            parts: parts
                                .get(&(key.concept.clone(), period))
                                .map_or(&[], Vec::as_slice),
                        };
                        let suspect = match ours.beside(&others) {
                            Beside::Rounded => {
                                result.count(
                                    "newest: equal within the rounding of the other reports",
                                );
                                continue;
                            }
                            Beside::Earlier => {
                                result.count(
                                    "newest: the other reports have an earlier number of ours",
                                );
                                continue;
                            }
                            Beside::Suspect(what) => Some(what),
                            Beside::Apart => None,
                        };
                        let difference = Difference {
                            check: Check::Newest,
                            item: measure.id.clone(),
                            period: name(column),
                            ours: value,
                            other: sign * in_our_shares(*filed, *other),
                            note: format!(
                                "{accession} of {filed}, {}",
                                suspect.unwrap_or(ANOTHER_NUMBER)
                            ),
                            settled: false,
                        };
                        match suspect {
                            Some(_) => result.differences.push(difference),
                            None => result.apart.push(difference),
                        }
                        continue;
                    }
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
            let mut sources = vec![filings(total)];
            for (id, minus) in parts {
                if let Some((figure, (part, _))) =
                    find(id).and_then(|figure| Some((figure, figure.number()?)))
                {
                    sum += if minus { -part } else { part };
                    tolerance += slack(figure);
                    sources.push(filings(figure));
                }
            }
            // A quarter that is the difference of two filings can have lines from other filings. Then a
            // later filing restated some of the lines, and they do not add up.
            let apart = sources.iter().any(|filings| filings.len() > 1)
                && sources.iter().any(|filings| *filings != sources[0]);
            if (sum - value).abs() <= tolerance {
                result.count("identity: equal");
            } else {
                result.differences.push(Difference {
                    check: Check::Identity,
                    item: identity.total.to_owned(),
                    period: name(column),
                    ours: value,
                    other: sum,
                    note: if apart {
                        OTHER_FILINGS
                    } else {
                        "sum of its lines"
                    }
                    .to_owned(),
                    settled: apart,
                });
            }
        }
        for (earnings, average) in [
            (BASIC_EARNINGS, "average_shares"),
            (DILUTED_EARNINGS, "diluted_average_shares"),
        ] {
            let number = |id| find(id).and_then(Figure::number).map(|(value, _)| value);
            let (Some(value), Some(income)) = (number(earnings), number(INCOME_OF_SHARES)) else {
                result.count("identity: skipped, a line is missing");
                continue;
            };
            let average = number(average).filter(|shares| !shares.is_zero());
            let (is_equal, other, equal, note) = if let Some(shares) = average {
                let other = income / shares;
                (
                    (value - other).abs() <= CENT + other.abs() * SHARE_TOLERANCE,
                    other,
                    "identity: equal",
                    "income divided by shares",
                )
            } else if let Some((_, unit, each)) = at_end(&position, column, earnings) {
                // A column without the average number of shares still has the number at the end of the
                // period. A fiscal year says what part of the income a share of this kind takes.
                let year = year_beside(&standardized.columns, &position, column, earnings, unit);
                let (is_equal, other, note) = without_average(value, each, year);
                (
                    is_equal,
                    other,
                    "identity: near, with the shares at the end of the period",
                    note,
                )
            } else {
                result.count("identity: skipped, a line is missing");
                continue;
            };
            if is_equal {
                result.count(equal);
            } else {
                result.differences.push(Difference {
                    check: Check::Identity,
                    item: earnings.to_owned(),
                    period: name(column),
                    ours: value,
                    other: other.round_dp(3),
                    note: note.to_owned(),
                    settled: false,
                });
            }
        }
        // Diluted earnings count more shares than the basic ones. A reason for it has its own kind of check.
        let earnings = |id| find(id).and_then(|figure| Some((figure, figure.number()?)));
        let pair = earnings(BASIC_EARNINGS)
            .zip(earnings(DILUTED_EARNINGS))
            .filter(|((_, (_, unit)), (_, (_, its_unit)))| unit == its_unit);
        if let Some(((basic, (value, _)), (diluted, (its_value, _)))) = pair {
            if is_within_basic(value, its_value, room(basic, diluted)) {
                result.count("dilution: within the basic earnings");
            } else {
                result.differences.push(Difference {
                    check: Check::Dilution,
                    item: DILUTED_EARNINGS.to_owned(),
                    period: name(column),
                    ours: its_value,
                    other: value,
                    note: "between zero and the basic earnings".to_owned(),
                    settled: false,
                });
            }
        }
    }
}

/// Tells whether diluted earnings per share fit the basic ones. They count more shares, so they are between
/// zero and the basic earnings, with the room that rounding gives.
fn is_within_basic(basic: Decimal, diluted: Decimal, room: Decimal) -> bool {
    let (low, high) = if basic.is_sign_negative() {
        (basic, Decimal::ZERO)
    } else {
        (Decimal::ZERO, basic)
    };
    low - room <= diluted && diluted <= high + room
}

/// Returns how far rounding can put diluted earnings per share outside the basic ones. Two numbers that filings
/// give with the same rounding keep their order. A number with another rounding, or a calculated one, can move
/// by its own rounding.
fn room(basic: &Figure, diluted: &Figure) -> Decimal {
    let is_reported = |figure: &Figure| matches!(figure, Figure::Reported { .. });
    let (one, other) = (slack(basic), slack(diluted));
    if is_reported(basic) && is_reported(diluted) && one == other {
        Decimal::ZERO
    } else {
        one + other
    }
}

/// Returns the earnings per share of a fiscal year and its income for each share at its end, for a quarter
/// to compare itself with. It is the fiscal year of the quarter, or the year before it until the annual report
/// arrives. A year counts only in the same unit, and only when the rounding of its earnings is smaller than
/// the tolerance of the comparison, because earnings near zero say nothing about the part of a share.
fn year_beside(
    columns: &[Column],
    position: &BTreeMap<&str, usize>,
    column: &Column,
    earnings: &str,
    unit: &str,
) -> Option<(Decimal, Decimal)> {
    if !matches!(column.span, Span::Quarter(_)) {
        return None;
    }
    columns
        .iter()
        .filter(|other| {
            other.span == Span::Year && (other.year == column.year || other.year + 1 == column.year)
        })
        .filter_map(|other| Some((other.year, at_end(position, other, earnings)?)))
        .filter(|(_, (whole, its_unit, each))| {
            *its_unit == unit && !each.is_zero() && CENT <= whole.abs() * AS_IN_YEAR_TOLERANCE
        })
        .max_by_key(|(year, _)| *year)
        .map(|(_, (whole, _, each))| (whole, each))
}

/// Compares earnings per share with the income for each share at the end of the period, for a report
/// without the average number of shares. `year` has the earnings per share of a fiscal year and its income
/// for each share at its end, for a quarter that has such a year beside it. Returns whether the numbers
/// fit, the number that the earnings were compared with, and how it was made.
fn without_average(
    value: Decimal,
    each: Decimal,
    year: Option<(Decimal, Decimal)>,
) -> (bool, Decimal, &'static str) {
    match year {
        Some((whole, each_of_year)) => {
            let part = each / each_of_year;
            let other = whole * part;
            let tolerance = CENT * (Decimal::ONE + part.abs()) + other.abs() * AS_IN_YEAR_TOLERANCE;
            (
                (value - other).abs() <= tolerance,
                other,
                "income for each share at the end of the period, as in the fiscal year",
            )
        }
        None => (
            is_near(value, each),
            each,
            "income divided by the shares at the end of the period",
        ),
    }
}

/// Tells whether earnings per share are near the income divided by the shares at the end of the period. It
/// finds a number in a wrong unit or a wrong sign, not a small difference.
fn is_near(value: Decimal, other: Decimal) -> bool {
    let within = |small: Decimal, large: Decimal| large.abs() <= small.abs() * END_OF_PERIOD_FACTOR;
    (value - other).abs() <= CENT
        || (value.is_sign_positive() == other.is_sign_positive()
            && within(value, other)
            && within(other, value))
}

/// Returns the earnings per share of a column, their unit, and its income for each share at the end of its period.
fn at_end<'a>(
    position: &BTreeMap<&str, usize>,
    column: &'a Column,
    earnings: &str,
) -> Option<(Decimal, &'a str, Decimal)> {
    let number = |id: &str| column.figures[*position.get(id)?].number();
    let (value, unit) = number(earnings)?;
    let (income, _) = number(INCOME_OF_SHARES)?;
    let (shares, _) = number(SHARES_AT_END).filter(|(shares, _)| !shares.is_zero())?;
    Some((value, unit, income / shares))
}

/// A measure in a fiscal year and in its four quarters.
struct FiscalYear<'a> {
    value: Decimal,
    sum: Decimal,
    figures: Vec<&'a Figure>,
    /// A company that changes its currency has years with quarters in two currencies. They have no sum.
    one_unit: bool,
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
        let mut units = BTreeSet::from([whole.number()?.1]);
        for quarter in 1..=4 {
            let figure = find(Span::Quarter(quarter))?;
            let (value, unit) = figure.number()?;
            sum += value;
            units.insert(unit);
            figures.push(figure);
        }
        figures.push(whole);
        Some(Self {
            value: whole.number()?.0,
            sum,
            figures,
            one_unit: units.len() == 1,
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

/// Looks in the filings for a reason why the quarters of a fiscal year cannot add up to the year.
///
/// Every number of the year must come from the same lines, apart from lines that are zero in the whole year.
/// Then the filings contradict each other in one of
/// two ways. The quarters of the company do not add up to its own amount since the start of the year: a
/// company does this when it restates the earlier quarters for inflation. Or two filings give different
/// values for the same part of the year.
fn contradiction(numbers: &Numbers<'_>, year: &FiscalYear<'_>) -> Option<&'static str> {
    let (quarters, whole) = year.figures.split_at(year.figures.len().checked_sub(1)?);
    let whole = whole.first()?.period();
    let start = whole.start?;
    let lines = year.concepts();
    let mut used: BTreeMap<&Concept, BTreeMap<Period, Vec<&Fact>>> = BTreeMap::new();
    for concept in lines.iter().flatten() {
        used.entry(concept)
            .or_insert_with(|| parts_of_year(numbers, concept, start, whole.end));
    }
    // A line that is zero in the whole year is in some filings and not in others. It changes no number.
    used.retain(|_, parts| {
        (parts.values().flatten()).any(|fact| fact.value.is_some_and(|value| !value.is_zero()))
    });
    if (lines.iter()).any(|line| used.keys().any(|concept| !line.contains(*concept))) {
        return None;
    }
    let mut restated = false;
    for parts in used.values() {
        if !adds_up_at_first(parts, quarters, start) {
            return Some(NOT_ADDITIVE);
        }
        restated |= parts.values().any(|facts| {
            facts.windows(2).any(|pair| {
                let (older, newer) = (amount(pair[0]), amount(pair[1]));
                (older.0 - newer.0).abs() > older.1.max(newer.1)
            })
        });
    }
    restated.then_some(TWO_VALUES)
}

/// Collects the numbers of one line inside a fiscal year, by period, from the oldest filing to the newest.
fn parts_of_year<'a>(
    numbers: &Numbers<'a>,
    concept: &Concept,
    start: Date,
    end: Date,
) -> BTreeMap<Period, Vec<&'a Fact>> {
    let mut parts: BTreeMap<Period, Vec<&Fact>> = BTreeMap::new();
    for fact in numbers.get(concept).into_iter().flatten() {
        if fact.period_start.is_some_and(|first| first >= start) && fact.period_end <= end {
            let period = Period {
                end: fact.period_end,
                start: fact.period_start,
            };
            parts.entry(period).or_default().push(fact);
        }
    }
    for facts in parts.values_mut() {
        facts.sort_by_key(|fact| fact.filing.filed);
    }
    parts
}

/// Returns the value of a fact and how much rounding can change it.
fn amount(fact: &Fact) -> (Decimal, Decimal) {
    let value = fact.value.unwrap_or_default();
    (value, rounding(value, fact.decimals))
}

/// Tells whether the first values that the filings gave for the quarters add up to the first values for the
/// time since the start of the year. A part that no filing gives is not compared.
fn adds_up_at_first(
    parts: &BTreeMap<Period, Vec<&Fact>>,
    quarters: &[&Figure],
    start: Date,
) -> bool {
    let first = |period: Period| Some(amount(parts.get(&period)?.first()?));
    let mut sum = Some((Decimal::ZERO, Decimal::ZERO));
    let mut before: Option<(Decimal, Decimal)> = None;
    for (position, quarter) in quarters.iter().enumerate() {
        let alone = first(quarter.period());
        let since_start = first(Period {
            end: quarter.period().end,
            start: Some(start),
        });
        sum = sum
            .zip(alone)
            .map(|(sum, alone)| (sum.0 + alone.0, sum.1 + alone.1));
        let from_before = before
            .zip(alone)
            .map(|(before, alone)| (before.0 + alone.0, before.1 + alone.1));
        if position > 0 {
            for other in [sum, from_before].into_iter().flatten() {
                if since_start.is_some_and(|total| (total.0 - other.0).abs() > total.1 + other.1) {
                    return false;
                }
            }
        }
        before = since_start;
    }
    true
}

/// The numbers of all filings for each line, without the parts of a line.
type Numbers<'a> = BTreeMap<Concept, Vec<&'a Fact>>;

/// Sorts the numbers of all filings by their line.
fn numbers(source: &Source) -> Numbers<'_> {
    let mut numbers = Numbers::new();
    for fact in &source.facts {
        if let (true, Some(_), Some(unit)) =
            (fact.dimensions.is_empty(), fact.value, fact.unit.as_deref())
        {
            let concept = Concept::new(&fact.namespace, &fact.tag, unit);
            numbers.entry(concept).or_default().push(fact);
        }
    }
    numbers
}

fn quarters(
    source: &Source,
    standardized: &Standardized,
    history: &[Standardized],
    result: &mut Comparison,
) {
    let numbers = numbers(source);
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
            if !year.one_unit {
                result.count("quarters: skipped, the periods have different units");
                continue;
            }
            if year.adds_up() || (rough && year.nearly_adds_up()) {
                result.count("quarters: equal");
                continue;
            }
            // They added up before a later filing restated only some of them, with the same lines. Or the
            // filings themselves contradict each other.
            let restated = history.iter().any(|known| {
                FiscalYear::of(known, column.year, position)
                    .is_some_and(|older| older.adds_up() && older.concepts() == year.concepts())
            });
            let settled = if restated {
                Some(RESTATED_IN_PART)
            } else {
                contradiction(&numbers, &year)
            };
            result.differences.push(Difference {
                check: Check::Quarters,
                item: measure.id.clone(),
                period: name(column),
                ours: year.value,
                other: year.sum,
                note: settled.unwrap_or("sum of the quarters").to_owned(),
                settled: settled.is_some(),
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

    /// A number that the service of the SEC gives for another report of the same period.
    fn read_elsewhere(tag: &str, value: i64, report: &str, filed: Date) -> Fact {
        let mut fact = served(tag, value, "USD");
        fact.filing.accession = report.to_owned();
        fact.filing.form = "20-F".to_owned();
        fact.filing.filed = filed;
        fact
    }

    fn measure(id: &str, tag: &str, statement: Statement, kind: Kind) -> Measure {
        Measure {
            id: id.to_owned(),
            statement,
            also_in: None,
            kind,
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
        }
    }

    fn source(facts: Vec<Fact>) -> Source {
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
                    measure("assets", ASSETS, Statement::Balance, Kind::Balance),
                    measure(
                        "liabilities_and_equity",
                        TOTAL,
                        Statement::Balance,
                        Kind::Balance,
                    ),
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

    /// A report writes 12,000 for earnings of 12 for each share. Its zeros can hide 500, which are half a unit
    /// after the correction.
    #[test]
    fn a_corrected_number_has_its_rounding_in_the_right_unit() {
        let written = fact("EarningsPerShareBasic", 12_000, "USD/shares", "");
        let written = Figure::reported(&written, false, None).expect("a number");
        let period = written.period();
        let thousandth = Decimal::new(1, 3);
        let factor = Figure::Given {
            value: thousandth,
            unit: "ratio".to_owned(),
            period,
            origin: Given::MistakenUnit,
            address: None,
        };
        let of_written = slack(&written);
        assert_eq!(of_written, Decimal::from(500));
        let corrected = Figure::Calculated {
            value: Decimal::from(12),
            unit: "USD/shares".to_owned(),
            period,
            formula: fg_core::figure::Formula::Product,
            measure: None,
            inputs: vec![written.clone(), factor],
            notes: Vec::new(),
            versions: Vec::new(),
        };
        assert_eq!(slack(&corrected), Decimal::new(5, 1));
        assert_eq!(mistaken_factor(&corrected), thousandth);
        assert_eq!(mistaken_factor(&written), Decimal::ONE);
    }

    #[test]
    fn equal_numbers_leave_nothing_to_explain() {
        let source = source(vec![
            fact(ASSETS, 101, "USD", ""),
            fact(TOTAL, 101, "USD", ""),
        ]);
        let reference = [served(ASSETS, 101, "USD"), served(TOTAL, 101, "USD")];
        let result = compare(&source, Reference::SameFilings(&reference));
        assert_eq!(found(&result), []);
        assert_eq!(result.counts.get("raw: equal"), Some(&2));
        assert_eq!(result.counts.get("newest: equal"), Some(&4));
        assert_eq!(result.counts.get("identity: equal"), Some(&3));
    }

    #[test]
    fn a_reading_of_other_reports_is_compared_by_period_and_not_by_filing() {
        let source = source(vec![
            fact(ASSETS, 101, "USD", ""),
            fact(TOTAL, 101, "USD", ""),
        ]);
        let day = date(2021, 4, 1);
        let reference = [
            read_elsewhere(ASSETS, 101, "other", day),
            read_elsewhere(TOTAL, 101, "other", day),
        ];
        let result = compare(&source, Reference::OtherFilings(&reference));
        assert_eq!(found(&result), []);
        assert_eq!(result.counts.get("newest: equal"), Some(&4));
        assert!(result.counts.keys().all(|name| !name.starts_with("raw")));
    }

    #[test]
    fn an_earlier_number_of_the_other_reports_is_enough() {
        let source = source(vec![
            fact(ASSETS, 101, "USD", ""),
            fact(TOTAL, 101, "USD", ""),
        ]);
        let reference = [
            read_elsewhere(ASSETS, 101, "other", date(2021, 4, 1)),
            read_elsewhere(ASSETS, 107, "later", date(2022, 4, 1)),
            read_elsewhere(TOTAL, 101, "other", date(2021, 4, 1)),
        ];
        let result = compare(&source, Reference::OtherFilings(&reference));
        assert_eq!(found(&result), []);
        assert_eq!(
            result
                .counts
                .get("newest: equal to an earlier number of the other reports"),
            Some(&2)
        );
    }

    /// Compares our assets with the numbers that other reports give for them. The total agrees in both.
    fn beside_other_reports(ours: i64, others: &[i64]) -> Comparison {
        let source = source(vec![
            fact(ASSETS, ours, "USD", ""),
            fact(ASSETS, 60, "USD", "Segment=North"),
            fact(TOTAL, ours, "USD", ""),
        ]);
        let mut reference = vec![read_elsewhere(TOTAL, ours, "other", date(2021, 4, 1))];
        for (year, other) in (2021..).zip(others) {
            let report = format!("other-{year}");
            reference.push(read_elsewhere(ASSETS, *other, &report, date(year, 4, 1)));
        }
        compare(&source, Reference::OtherFilings(&reference))
    }

    /// Returns the notes of the differences of the comparison with the other reports, for the assets.
    fn suspects(result: &Comparison) -> Vec<&str> {
        result
            .differences
            .iter()
            .filter(|difference| difference.check == Check::Newest && difference.item == "assets")
            .map(|difference| {
                assert!(!difference.settled, "{difference:?}");
                let (_, what) = difference
                    .note
                    .split_once(", ")
                    .expect("a filing and a note");
                what
            })
            .collect()
    }

    #[test]
    fn a_number_that_another_report_gives_differently_is_no_problem() {
        let result = beside_other_reports(101, &[107]);
        assert_eq!(suspects(&result), [""; 0]);
        let apart: Vec<_> = result
            .apart
            .iter()
            .map(|difference| {
                (
                    difference.item.as_str(),
                    difference.note.ends_with(ANOTHER_NUMBER),
                )
            })
            .collect();
        assert_eq!(apart, [("assets", true), ("assets", true)]);
    }

    #[test]
    fn a_number_that_another_report_rounds_is_equal() {
        // The other report is in thousands and adds rounded numbers, so its total is one thousand away.
        let result = beside_other_reports(1_012_800, &[1_012_000]);
        assert_eq!(suspects(&result), [""; 0]);
        assert_eq!(result.apart.len(), 0);
        assert_eq!(
            result
                .counts
                .get("newest: equal within the rounding of the other reports"),
            Some(&2)
        );
    }

    #[test]
    fn an_earlier_number_of_ours_in_the_other_reports_is_equal() {
        let restated = |tag: &str| {
            let mut fact = fact(tag, 101, "USD", "");
            fact.filing.accession = "two".to_owned();
            fact.filing.filed = date(2022, 2, 1);
            fact.place.accession = "two".to_owned();
            fact
        };
        let source = source(vec![
            fact(ASSETS, 107, "USD", ""),
            fact(TOTAL, 107, "USD", ""),
            restated(ASSETS),
            restated(TOTAL),
        ]);
        let day = date(2021, 4, 1);
        let reference = [
            read_elsewhere(ASSETS, 107, "other", day),
            read_elsewhere(TOTAL, 107, "other", day),
        ];
        let result = compare(&source, Reference::OtherFilings(&reference));
        assert_eq!(suspects(&result), [""; 0]);
        assert_eq!(result.apart.len(), 0);
        assert_eq!(
            result
                .counts
                .get("newest: the other reports have an earlier number of ours"),
            Some(&4)
        );
    }

    #[test]
    fn the_mark_of_a_reading_mistake_stays_open() {
        let sign = "the other report has the opposite sign";
        assert_eq!(suspects(&beside_other_reports(101, &[-101])), [sign; 2]);
        assert_eq!(
            suspects(&beside_other_reports(1_012_345, &[-1_012_000])),
            [sign; 2]
        );
        assert_eq!(
            suspects(&beside_other_reports(1_012_345, &[-1_011_000])),
            [sign; 2]
        );
        let unit = "the other report differs by a power of ten";
        assert_eq!(suspects(&beside_other_reports(101_000, &[101])), [unit; 2]);
        let part = "the other report has the number of a part of the company";
        assert_eq!(suspects(&beside_other_reports(101, &[60])), [part; 2]);
    }

    #[test]
    fn a_sign_that_a_later_report_corrects_is_no_mistake() {
        let result = beside_other_reports(1_402_116, &[-1_401_184, 1_401_184]);
        assert_eq!(suspects(&result), [""; 0]);
        assert_eq!(result.apart.len(), 2);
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
            found(&compare(&source, Reference::SameFilings(&reference))),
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
        let result = compare(&source(facts), Reference::SameFilings(&reference));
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
        assert_eq!(
            found(&compare(&source(facts), Reference::SameFilings(&reference))),
            []
        );
    }

    #[test]
    fn without_a_second_reading_the_numbers_are_compared_with_each_other() {
        let source = source(vec![
            fact(ASSETS, 111, "USD", ""),
            fact(TOTAL, 101, "USD", ""),
        ]);
        let result = compare(&source, Reference::None);
        assert!(
            found(&result)
                .iter()
                .all(|(check, ..)| *check == Check::Identity)
        );
        assert_eq!(found(&result).len(), 3);
        assert_eq!(result.counts.get("raw: equal"), None);
        assert_eq!(result.counts.get("newest: equal"), None);
    }

    #[test]
    fn a_concept_has_the_name_of_its_taxonomy_in_every_version() {
        let named = |namespace: &str| Concept::new(namespace, REVENUE, "USD").taxonomy;
        assert_eq!(named("http://fasb.org/us-gaap/2025"), "us-gaap");
        assert_eq!(named("us-gaap"), "us-gaap");
        assert_eq!(
            named("http://xbrl.ifrs.org/taxonomy/2014-03-05/ifrs-full"),
            named("http://xbrl.ifrs.org/taxonomy/2017-03-09/ifrs-full"),
        );
        assert_eq!(
            named("http://xbrl.ifrs.org/taxonomy/2017-03-09/ifrs-full"),
            "ifrs-full"
        );
    }

    const REVENUE: &str = "Revenues";
    const SALES: &str = "SalesRevenueNet";

    /// One amount of revenue of 2020, from the first month to the last one, in a report of its own.
    fn revenue(months: (i8, i8), value: i64, unit: &str, report: &str, filed: Date) -> Fact {
        let last = date(2020, months.1, 1).last_of_month();
        let form = if months == (1, 12) { "10-K" } else { "10-Q" };
        let mut fact = fact(REVENUE, value, unit, "");
        fact.filing.accession = report.to_owned();
        fact.filing.form = form.to_owned();
        fact.filing.filed = filed;
        fact.place.accession = report.to_owned();
        fact.statement = Some(Statement::Income);
        fact.period_start = Some(date(2020, months.0, 1));
        fact.period_end = last;
        fact
    }

    /// The reports of a year of revenue. Each report of a quarter gives the quarter and the amount since the
    /// start of the year.
    fn reports_of_a_year(nine_months: i64, first_unit: &str) -> Vec<Fact> {
        vec![
            revenue((1, 3), 101, first_unit, "first", date(2020, 5, 1)),
            revenue((4, 6), 102, "USD", "second", date(2020, 8, 1)),
            revenue((1, 6), 203, "USD", "second", date(2020, 8, 1)),
            revenue((7, 9), 103, "USD", "third", date(2020, 11, 1)),
            revenue((1, 9), nine_months, "USD", "third", date(2020, 11, 1)),
            revenue((1, 12), 451, "USD", "year", date(2021, 2, 1)),
        ]
    }

    /// A company with revenue, which has two possible lines.
    fn with_revenue(facts: Vec<Fact>) -> Source {
        let mut source = source(facts);
        let mut revenue = measure("revenue", REVENUE, Statement::Income, Kind::Flow);
        let other = measure("revenue", SALES, Statement::Income, Kind::Flow);
        for (standard, alternatives) in other.tags {
            revenue
                .tags
                .entry(standard)
                .or_default()
                .extend(alternatives);
        }
        source.measures.measures.push(revenue);
        source
    }

    fn year_of_revenue(nine_months: i64, first_unit: &str) -> Source {
        with_revenue(reports_of_a_year(nine_months, first_unit))
    }

    fn notes(result: &Comparison) -> Vec<(&str, bool)> {
        result
            .differences
            .iter()
            .filter(|difference| difference.check == Check::Quarters)
            .map(|difference| (&*difference.note, difference.settled))
            .collect()
    }

    #[test]
    fn quarters_that_add_up_leave_nothing_to_explain() {
        let result = compare(&year_of_revenue(306, "USD"), Reference::None);
        assert_eq!(notes(&result), []);
        assert_eq!(result.counts.get("quarters: equal"), Some(&1));
    }

    #[test]
    fn quarters_that_the_company_does_not_add_up_are_settled_by_its_filings() {
        // The third report says 339 since the start of the year, and its own quarters give 306.
        let result = compare(&year_of_revenue(339, "USD"), Reference::None);
        assert_eq!(notes(&result), [(NOT_ADDITIVE, true)]);
    }

    #[test]
    fn quarters_in_two_currencies_have_no_sum() {
        let result = compare(&year_of_revenue(306, "MXN"), Reference::None);
        assert_eq!(notes(&result), []);
        assert_eq!(
            result
                .counts
                .get("quarters: skipped, the periods have different units"),
            Some(&1)
        );
    }

    #[test]
    fn two_values_for_a_part_of_the_year_are_settled_by_the_filings() {
        // The quarters add up in the first reports. Then a corrected report changes the nine months.
        let mut facts = reports_of_a_year(306, "USD");
        facts.push(revenue(
            (1, 9),
            339,
            "USD",
            "third again",
            date(2020, 12, 1),
        ));
        let result = compare(&with_revenue(facts), Reference::None);
        assert_eq!(notes(&result), [(TWO_VALUES, true)]);
    }

    #[test]
    fn a_quarter_from_another_line_stays_open() {
        let mut facts = reports_of_a_year(339, "USD");
        for fact in &mut facts {
            if fact.filing.accession == "first" {
                fact.tag = SALES.to_owned();
            }
        }
        let result = compare(&with_revenue(facts), Reference::None);
        assert_eq!(notes(&result), [("sum of the quarters", false)]);
    }

    /// A year of 1.42 for each share with an income of 1.59 for each share at its end: a share of this kind
    /// takes 89% of the income.
    fn in_a_year(value: Decimal, each: Decimal) -> (bool, Decimal, &'static str) {
        without_average(
            value,
            each,
            Some((Decimal::new(142, 2), Decimal::new(159, 2))),
        )
    }

    #[test]
    fn a_quarter_takes_the_part_of_the_income_that_its_year_takes() {
        let (fits, other, _) = in_a_year(Decimal::new(15, 2), Decimal::new(168, 3));
        assert!(fits);
        assert_eq!(other.round_dp(3), Decimal::new(150, 3));
        // The number of shares changed in the year.
        assert!(in_a_year(Decimal::new(18, 2), Decimal::new(168, 3)).0);
    }

    #[test]
    fn a_quarter_with_the_earnings_of_a_longer_period_is_found() {
        let (fits, _, note) = in_a_year(Decimal::new(38, 2), Decimal::new(168, 3));
        assert!(!fits);
        assert!(note.ends_with("as in the fiscal year"));
        // A loss with the sign of a profit.
        assert!(!in_a_year(Decimal::new(15, 2), Decimal::new(-168, 3)).0);
    }

    #[test]
    fn a_year_allows_other_shares_but_not_another_unit() {
        let alone = |value: i64, each: i64| {
            without_average(Decimal::new(value, 2), Decimal::new(each, 2), None).0
        };
        assert!(alone(142, 159));
        assert!(alone(100, 200));
        assert!(!alone(100, 201));
        assert!(!alone(142, 159_000));
        assert!(!alone(-142, 159));
        // Both round to nothing.
        assert!(alone(0, 1));
        assert!(!alone(0, 159));
    }

    const EARNINGS: &str = "EarningsPerShareBasic";
    const INCOME: &str = "NetIncomeLoss";
    const SHARES: &str = "CommonStockSharesOutstanding";

    /// The reports of a year with an income of 300 in each quarter and 100 shares, so 3 for each share in a
    /// quarter. No report gives the average number of shares.
    fn year_of_earnings(second_quarter: i64, with_year: bool) -> Source {
        let reports = [
            ((1, 3), "first", date(2020, 5, 1)),
            ((4, 6), "second", date(2020, 8, 1)),
            ((7, 9), "third", date(2020, 11, 1)),
            ((1, 12), "year", date(2021, 2, 1)),
        ];
        let mut facts = Vec::new();
        for (months, report, filed) in reports {
            let quarters = match months {
                (1, 12) if with_year => 4,
                (1, 12) => continue,
                _ => 1,
            };
            let per_share = if months == (4, 6) {
                second_quarter
            } else {
                3 * quarters
            };
            let line = |tag: &str, value: i64, unit: &str| {
                let mut fact = revenue(months, value, unit, report, filed);
                fact.tag = tag.to_owned();
                fact
            };
            let mut shares = line(SHARES, 100, "shares");
            shares.period_start = None;
            shares.statement = Some(Statement::Balance);
            facts.extend([
                line(EARNINGS, per_share, "USD/shares"),
                line(INCOME, 300 * quarters, "USD"),
                shares,
            ]);
        }
        let mut source = source(facts);
        let quantity = |quantity, measure: Measure| Measure {
            quantity,
            ..measure
        };
        source.measures.measures.extend([
            quantity(
                Quantity::PerShare,
                measure(
                    "earnings_per_share",
                    EARNINGS,
                    Statement::Income,
                    Kind::Average,
                ),
            ),
            measure(INCOME_OF_SHARES, INCOME, Statement::Income, Kind::Flow),
            quantity(
                Quantity::Shares,
                measure(SHARES_AT_END, SHARES, Statement::Balance, Kind::Balance),
            ),
        ]);
        source
    }

    #[test]
    fn a_quarter_without_average_shares_is_compared_with_its_fiscal_year() {
        // The second quarter gives the earnings of the half year.
        let result = compare(&year_of_earnings(6, true), Reference::None);
        let given: Vec<_> = result
            .differences
            .iter()
            .map(|difference| {
                (
                    &*difference.item,
                    &*difference.period,
                    difference.ours,
                    difference.other,
                    difference.settled,
                )
            })
            .collect();
        let half_year = (
            "earnings_per_share",
            "2020Q2",
            Decimal::from(6),
            Decimal::from(3),
            false,
        );
        assert_eq!(given, [half_year]);
        let right = compare(&year_of_earnings(3, true), Reference::None);
        assert!(right.differences.is_empty(), "{:?}", found(&right));
    }

    #[test]
    fn a_quarter_without_a_year_beside_it_has_the_rule_of_a_year() {
        // Twice the income for each share is still within the factor.
        let result = compare(&year_of_earnings(6, false), Reference::None);
        assert!(result.differences.is_empty(), "{:?}", found(&result));
        let result = compare(&year_of_earnings(7, false), Reference::None);
        assert_eq!(found(&result).len(), 1);
    }

    #[test]
    fn diluted_earnings_are_between_zero_and_the_basic_ones() {
        let fits = |basic: i64, diluted: i64, room: i64| {
            let cents = |number| Decimal::new(number, 2);
            is_within_basic(cents(basic), cents(diluted), cents(room))
        };
        assert!(fits(58, 58, 0));
        assert!(fits(58, 40, 0));
        assert!(!fits(58, 59, 0));
        assert!(fits(58, 59, 1));
        assert!(!fits(58, 73, 1));
        // A loss has the same rule on the other side of zero.
        assert!(fits(-58, -58, 0));
        assert!(!fits(-58, -73, 1));
        assert!(!fits(58, -40, 1));
        assert!(!fits(-58, 40, 1));
        assert!(fits(0, 0, 0));
        assert!(fits(0, -1, 1));
    }

    #[test]
    fn diluted_earnings_above_the_basic_ones_are_found() {
        const DILUTED: &str = "EarningsPerShareDiluted";
        let with_diluted = |first_quarter: i64, decimals: Option<i32>| {
            let plain = year_of_earnings(3, true);
            let mut diluted = revenue(
                (1, 3),
                first_quarter,
                "USD/shares",
                "first",
                date(2020, 5, 1),
            );
            diluted.tag = DILUTED.to_owned();
            diluted.decimals = decimals.or(diluted.decimals);
            let mut source = source(plain.facts.into_iter().chain([diluted]).collect());
            source.measures = plain.measures;
            source.measures.measures.push(Measure {
                quantity: Quantity::PerShare,
                ..measure(DILUTED_EARNINGS, DILUTED, Statement::Income, Kind::Average)
            });
            compare(&source, Reference::None)
        };
        let result = with_diluted(4, None);
        let above = (Check::Dilution, DILUTED_EARNINGS, Decimal::ONE);
        assert_eq!(found(&result), [above]);
        assert_eq!(result.differences[0].period, "2020Q1");
        assert!(with_diluted(3, None).differences.is_empty());
        assert!(with_diluted(2, None).differences.is_empty());
        // A number that is rounded to tens can be above a number that is not.
        assert!(with_diluted(4, Some(-1)).differences.is_empty());
    }
}
