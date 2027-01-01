//! Reads measures from single filings. Everything here stays inside one filing and one period, so the
//! numbers that are added always belong together.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::civil::Date;
use rust_decimal::Decimal;

use crate::calendar::{Calendar, Slot};
use crate::fact::{Fact, FilingKey, Line, Statement};
use crate::measures::{AccountingStandard, Alternative, Kind, Origin, Resolved, Term};
use crate::period::Period;

/// Largest power of ten that a precision may have. The numbers themselves have fewer digits.
const LARGEST_POWER: i32 = 27;

/// A period that a statement of a filing shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub period: Period,
    /// The statement has a real column for it, not only some numbers that a note repeats.
    pub column: bool,
}

/// Tags of the lines of a statement that have a number for one period.
#[derive(Default)]
struct Tags<'a> {
    all: BTreeSet<&'a str>,
    /// The ones with a number inside the statement, and not only in a note.
    placed: BTreeSet<&'a str>,
    /// The ones of `all` whose number is not zero.
    amounts: BTreeSet<&'a str>,
    /// The ones of `placed` whose number is not zero.
    placed_amounts: BTreeSet<&'a str>,
}

/// A way to count the lines of a column.
type Count = fn(&Tags<'_>) -> usize;

/// How full the columns of one statement of a filing are.
struct Fullness {
    statement: Statement,
    lines: Count,
    /// Lines of the fullest column.
    most_lines: usize,
    amounts: Count,
    /// Lines with an amount of the column that has the most of them.
    most_amounts: usize,
}

impl Fullness {
    /// Tells whether the numbers of one period are a column of the statement, and not only some numbers that
    /// a note repeats.
    ///
    /// A form with fixed lines gives a zero for each line that a company does not use. Some companies leave
    /// those lines out of the columns of earlier periods, so such a column has few lines and all its amounts.
    fn is_column(&self, tags: &Tags<'_>) -> bool {
        let (lines, amounts) = ((self.lines)(tags), (self.amounts)(tags));
        lines * 2 >= self.most_lines || (amounts > 0 && amounts * 2 >= self.most_amounts)
    }
}

/// One filing with the periods of its statements.
#[derive(Debug)]
pub(crate) struct Report<'a> {
    pub key: &'a FilingKey,
    shown: BTreeMap<(Statement, Slot), Shown>,
}

impl Report<'_> {
    /// Returns the period of a column of a statement.
    pub fn column(&self, statement: Statement, slot: Slot) -> Option<Period> {
        self.shown
            .get(&(statement, slot))
            .filter(|shown| shown.column)
            .map(|shown| shown.period)
    }

    /// Lists the periods for which a statement has a column.
    pub fn columns(&self) -> impl Iterator<Item = (Statement, Slot, Period)> {
        self.shown
            .iter()
            .filter(|(_, shown)| shown.column)
            .map(|(&(statement, slot), shown)| (statement, slot, shown.period))
    }
}

/// How a number was read. Two numbers with the same recipe have the same meaning. Each accounting standard
/// has its own alternatives, so the standard is a part of the recipe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Recipe<'a> {
    standard: &'a str,
    alternative: usize,
    present: Vec<bool>,
}

/// A fact that makes a value, alone or with others.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part<'a> {
    pub fact: &'a Fact,
    /// It is taken away.
    pub minus: bool,
    /// What the number is multiplied by, because the filing gives it in a wrong unit.
    pub correction: Option<Decimal>,
}

/// The value of a measure in one filing.
#[derive(Clone, Debug)]
pub(crate) struct Reading<'a> {
    /// Position of the filing in the order of publication.
    pub filing: usize,
    pub slot: Slot,
    pub period: Period,
    pub value: Decimal,
    /// Largest difference that rounding explains.
    pub tolerance: Decimal,
    pub recipe: Recipe<'a>,
    /// Facts that make the value.
    pub parts: Vec<Part<'a>>,
    /// No line of the statement has it.
    pub apart: bool,
}

/// All values of the measures of one company, by measure and period, with the oldest filing first.
pub(crate) type Readings<'a> = BTreeMap<(usize, Slot), Vec<Reading<'a>>>;

/// Reads all measures from all filings of a company.
pub(crate) fn read<'a>(
    measures: &[Resolved],
    standards: &[AccountingStandard],
    calendar: Calendar,
    facts: &'a [Fact],
    lines: &'a [Line],
) -> (Vec<Report<'a>>, Readings<'a>) {
    let mut by_filing: HashMap<&str, Content<'a>> = HashMap::new();
    for line in lines {
        let Some(statement) = line.statement else {
            continue;
        };
        let content = by_filing
            .entry(&line.filing.accession)
            .or_insert_with(|| Content::new(&line.filing));
        if !line.heading {
            content
                .face
                .insert((statement, &line.namespace, line.tag.as_str()));
        }
    }
    let needed: BTreeSet<&str> = measures.iter().flat_map(Resolved::names).collect();
    for fact in facts {
        let Some(content) = by_filing.get_mut(fact.filing.accession.as_str()) else {
            continue;
        };
        content.standard.get_or_insert(&fact.standard);
        if fact.value.is_none() || fact.unit.is_none() {
            continue;
        }
        let face = Statement::ALL
            .into_iter()
            .any(|statement| content.shows(statement, fact));
        if face || needed.contains(fact.tag.as_str()) {
            content.facts.entry(&fact.tag).or_default().push(fact);
        }
    }
    let mut contents: Vec<Content<'a>> = by_filing.into_values().collect();
    contents.sort_by_key(|content| (content.key.filed, &content.key.accession));
    let mut reports = Vec::new();
    let mut readings = Readings::new();
    for (filing, content) in contents.iter_mut().enumerate() {
        let report = Report {
            key: content.key,
            shown: content.shown(calendar),
        };
        content.end = report
            .columns()
            .filter(|(statement, ..)| *statement == Statement::Balance)
            .map(|(_, _, period)| period.end)
            .max();
        let standard = standards
            .iter()
            .find(|standard| content.standard == Some(standard.id.as_str()));
        for (index, entry) in measures.iter().enumerate() {
            for (slot, period) in periods(&report, entry) {
                if let Some(reading) = content.read(entry, standard, filing, slot, period) {
                    readings.entry((index, slot)).or_default().push(reading);
                }
            }
        }
        reports.push(report);
    }
    (reports, readings)
}

/// Lists the periods for which a filing can have a measure.
fn periods(report: &Report, entry: &Resolved) -> Vec<(Slot, Period)> {
    let shown = report
        .shown
        .iter()
        .filter(|((statement, _), _)| *statement == entry.measure.statement);
    if entry.measure.kind != Kind::Balance || entry.measure.statement == Statement::Balance {
        return shown
            .map(|(&(_, slot), shown)| (slot, shown.period))
            .collect();
    }
    // A balance inside a statement of flows, such as the cash at the end of the year.
    let ends: BTreeMap<Slot, Period> = shown
        .map(|(&(_, slot), shown)| (Slot::quarter(slot.year, slot.last), shown.period.closing()))
        .collect();
    ends.into_iter().collect()
}

/// One way to read a measure from a filing.
#[derive(Clone, Copy)]
struct Way<'m> {
    entry: &'m Resolved,
    /// Accounting standard of the filing, if the rules know it.
    standard: Option<&'m AccountingStandard>,
    /// Position of the alternative among those of the measure for this standard.
    index: usize,
}

/// The facts and lines of one filing.
struct Content<'a> {
    key: &'a FilingKey,
    /// Statement, taxonomy and tag of each line.
    face: BTreeSet<(Statement, &'a String, &'a str)>,
    facts: HashMap<&'a str, Vec<&'a Fact>>,
    /// Accounting standard that its numbers name. A filing without numbers has none.
    standard: Option<&'a str>,
    /// Last day of the balance sheet, which is the day that the report is about.
    end: Option<Date>,
}

impl<'a> Content<'a> {
    fn new(key: &'a FilingKey) -> Self {
        Self {
            key,
            face: BTreeSet::new(),
            facts: HashMap::new(),
            standard: None,
            end: None,
        }
    }

    /// Tells whether a line of a statement has the tag of a fact.
    fn shows(&self, statement: Statement, fact: &Fact) -> bool {
        self.face
            .contains(&(statement, &fact.namespace, fact.tag.as_str()))
    }

    /// Finds the periods of the statements. A column has at least half as many lines as the fullest one, or at
    /// least half as many lines with an amount. Numbers that are only in a note do not count, such as the
    /// results of each quarter in a yearly report.
    fn shown(&self, calendar: Calendar) -> BTreeMap<(Statement, Slot), Shown> {
        let mut tags: BTreeMap<(Statement, Slot), BTreeMap<Period, Tags<'_>>> = BTreeMap::new();
        for fact in self.facts.values().flatten() {
            let period = Period::of(fact);
            if !fact.dimensions.is_empty() {
                continue;
            }
            let Some(slot) = calendar.slot(period) else {
                continue;
            };
            let has_amount = fact.value.is_some_and(|value| !value.is_zero());
            for statement in Statement::ALL {
                let moment = statement == Statement::Balance;
                if period.start.is_none() == moment && self.shows(statement, fact) {
                    let column = tags
                        .entry((statement, slot))
                        .or_default()
                        .entry(period)
                        .or_default();
                    let placed = fact.statement == Some(statement);
                    column.all.insert(&fact.tag);
                    if placed {
                        column.placed.insert(&fact.tag);
                    }
                    if has_amount {
                        column.amounts.insert(&fact.tag);
                    }
                    if placed && has_amount {
                        column.placed_amounts.insert(&fact.tag);
                    }
                }
            }
        }
        let fullest = |statement: Statement, count: Count| {
            tags.iter()
                .filter(|((other, _), _)| *other == statement)
                .flat_map(|(_, periods)| periods.values().map(count))
                .max()
                .unwrap_or(0)
        };
        // The place of a number tells a statement from a note, but some filings have few known places.
        let rules = Statement::ALL.map(|statement| {
            let all: [Count; 2] = [|tags| tags.all.len(), |tags| tags.amounts.len()];
            let placed: [Count; 2] = [|tags| tags.placed.len(), |tags| tags.placed_amounts.len()];
            let known = fullest(statement, placed[0]) * 2 >= fullest(statement, all[0]);
            let [lines, amounts] = if known { placed } else { all };
            Fullness {
                statement,
                lines,
                most_lines: fullest(statement, lines),
                amounts,
                most_amounts: fullest(statement, amounts),
            }
        });
        tags.iter()
            .filter_map(|(&(statement, slot), periods)| {
                let rule = rules.iter().find(|rule| rule.statement == statement)?;
                let (&period, tags) = periods
                    .iter()
                    .max_by_key(|(period, tags)| ((rule.lines)(tags), **period))?;
                let column = rule.is_column(tags);
                Some(((statement, slot), Shown { period, column }))
            })
            .collect()
    }

    /// Reads a measure for one period with the first alternative that the filing has.
    fn read(
        &self,
        entry: &Resolved,
        standard: Option<&AccountingStandard>,
        filing: usize,
        slot: Slot,
        period: Period,
    ) -> Option<Reading<'a>> {
        if entry.is_wrong(&self.key.accession, slot) {
            return None;
        }
        let mut reading =
            entry
                .alternatives(self.standard?)
                .enumerate()
                .find_map(|(index, alternative)| {
                    let way = Way {
                        entry,
                        standard,
                        index,
                    };
                    self.sum(&way, alternative, slot, period)
                })?;
        reading.filing = filing;
        Some(reading)
    }

    fn sum(
        &self,
        way: &Way<'_>,
        Alternative(terms): &Alternative,
        slot: Slot,
        period: Period,
    ) -> Option<Reading<'a>> {
        let Way { entry, index, .. } = *way;
        let mut parts = Vec::new();
        let mut present = Vec::new();
        let mut value = Decimal::ZERO;
        let mut tolerance = Decimal::ZERO;
        let mut apart = true;
        for term in terms {
            let found = self.find(way, term, period);
            present.push(found.is_some());
            let Some((fact, number)) = found else {
                if term.optional {
                    continue;
                }
                return None;
            };
            let minus = term.minus != (term.either_sign && number.is_sign_negative());
            let correction = entry.correction(number);
            let factor = correction.unwrap_or(Decimal::ONE);
            let number = number.checked_mul(factor)?;
            let signed = if minus { -number } else { number };
            value = value.checked_add(signed)?;
            tolerance = tolerance.checked_add(rounding(fact.decimals).checked_mul(factor)?)?;
            apart &= term.origin != Origin::Face;
            parts.push(Part {
                fact,
                minus,
                correction,
            });
        }
        (!parts.is_empty()).then_some(Reading {
            filing: 0,
            slot,
            period,
            value,
            tolerance,
            recipe: Recipe {
                standard: self.standard?,
                alternative: index,
                present,
            },
            parts,
            apart,
        })
    }

    /// Finds the fact of a term. A note can repeat a number of the statement, sometimes rounded, so the
    /// one in the statement goes first, and then the most precise one.
    fn find(&self, way: &Way<'_>, term: &Term, period: Period) -> Option<(&'a Fact, Decimal)> {
        let Way {
            entry,
            standard,
            index,
        } = *way;
        let shared = |fact: &Fact| standard.is_some_and(|known| known.shares(&fact.namespace));
        let statement = entry.measure.statement;
        let named = |name| self.facts.get(name).into_iter().flatten().copied();
        term.names().find_map(|name| {
            named(name)
                .filter(|fact| {
                    fact.dimensions == term.dimensions
                        && term.since.is_none_or(|day| fact.period_end >= day)
                        && term.filed_before.is_none_or(|day| fact.filing.filed < day)
                        && entry.accepts(index, term, shared(fact))
                        && fact
                            .unit
                            .as_deref()
                            .is_some_and(|unit| entry.measure.quantity.has_unit(unit))
                        && match term.origin {
                            Origin::Face => {
                                Period::of(fact) == period && self.shows(statement, fact)
                            }
                            Origin::Note => Period::of(fact) == period,
                            // The cover is about the period of the report, which is the last one.
                            Origin::Cover => {
                                fact.period_end >= period.end && self.end == Some(period.end)
                            }
                        }
                })
                .filter_map(|fact| Some((fact, fact.value?)))
                .min_by_key(|(fact, _)| {
                    let digits = fact.decimals.unwrap_or(i32::MAX);
                    (fact.statement != Some(statement), Reverse(digits))
                })
        })
    }
}

/// Returns the size of one step of the reported precision. An exact number has none.
pub(crate) fn rounding(decimals: Option<i32>) -> Decimal {
    let Some(decimals) = decimals else {
        return Decimal::ZERO;
    };
    let power = decimals.clamp(-LARGEST_POWER, LARGEST_POWER);
    let ten = Decimal::TEN;
    (0..power.unsigned_abs()).fold(Decimal::ONE, |step, _| {
        if power < 0 { step * ten } else { step / ten }
    })
}
