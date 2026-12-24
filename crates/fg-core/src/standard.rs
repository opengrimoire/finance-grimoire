//! Standardized statements: the same measures for each company, by year, quarter and last 12 months.
//!
//! Filings give years and the time since the start of the year, and later filings restate older periods.
//! This module picks the filings of each column, takes missing quarters from longer periods, and never
//! mixes two filings that a restatement separates.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use jiff::ToSpan;
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::basis::{Basis, Observation, Path};
use crate::calendar::{Calendar, Slot, has_length};
use crate::fact::{Fact, Line, Statement};
use crate::figure::{Figure, Formula, Given, Missing, NotApplicable};
use crate::measures::{Combination, Kind, Measure, Measures, Quantity, Resolved};
use crate::period::Period;
use crate::reading::{Part, Reading, Readings, Report, read};
use crate::split::Split;

/// Decimals of a quotient. The data files have as many.
const QUOTIENT_DECIMALS: u32 = 8;
/// A period whose first report came later than this was first published in a filing that is not here.
const LATEST_REPORT_DAYS: i32 = 150;
/// Equal numbers that two columns need before a line of one may complete the other.
const SHARED_NUMBERS: usize = 3;

/// The time that a column covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "quarter", rename_all = "snake_case")]
pub enum Span {
    /// One quarter, from 1 to 4.
    Quarter(u8),
    /// The four quarters that end with this one.
    LastTwelveMonths(u8),
    /// The fiscal year.
    Year,
}

/// The measures of one period.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Column {
    /// Fiscal year, named after the calendar year in which it ends.
    pub year: i16,
    /// What part of the year it is.
    pub span: Span,
    /// The days that it covers.
    pub period: Period,
    /// Day on which the first report of the period became public, if that report is here.
    pub published: Option<Date>,
    /// One figure for each measure, in the order of the measures.
    pub figures: Vec<Figure>,
}

/// A calculation with numbers of two filings, when no period proves that they have the same basis.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Assumption {
    /// Position of the measure.
    pub measure: usize,
    /// Fiscal year.
    pub year: i16,
    /// Quarter in which the column ends.
    pub quarter: u8,
    /// The column covers the 12 months until the end of the quarter, and not only the quarter.
    pub twelve_months: bool,
    /// Accession numbers of the two filings.
    pub filings: [String; 2],
}

/// The standardized statements of one company, as they were known on one day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Standardized {
    /// All periods, from the oldest to the newest.
    pub columns: Vec<Column>,
    /// Calculations that no other number proves.
    pub assumptions: BTreeSet<Assumption>,
}

/// The numbers of a company, ready to be shown as they were known on any day.
#[derive(Debug)]
pub struct Standardizer<'a> {
    measures: Vec<Resolved>,
    /// Measures in an order in which each formula comes after its inputs.
    order: Vec<usize>,
    reports: Vec<Report<'a>>,
    readings: Readings<'a>,
    splits: Vec<Split>,
}

impl<'a> Standardizer<'a> {
    /// Reads the measures of one company from all its filings.
    ///
    /// The measures must be valid, see [`Measures::validate`].
    #[must_use]
    pub fn new(
        measures: &Measures,
        splits: &[Split],
        company: &str,
        calendar: Calendar,
        facts: &'a [Fact],
        lines: &'a [Line],
    ) -> Self {
        let resolved = measures.resolve(company);
        let (reports, readings) = read(&resolved, calendar, facts, lines);
        Self {
            order: order(measures, &resolved),
            measures: resolved,
            reports,
            readings,
            splits: splits
                .iter()
                .filter(|split| split.company == company)
                .cloned()
                .collect(),
        }
    }

    /// Returns the days on which filings became public, from the oldest to the newest.
    #[must_use]
    pub fn dates(&self) -> BTreeSet<Date> {
        self.reports.iter().map(|report| report.key.filed).collect()
    }

    /// Builds all columns with the filings that were public on a day. Without a day, it uses all.
    #[must_use]
    pub fn known_at(&self, day: Option<Date>) -> Standardized {
        let count = self
            .reports
            .partition_point(|report| day.is_none_or(|day| report.key.filed <= day));
        let splits = self
            .reports
            .iter()
            .take(count)
            .map(|report| {
                self.splits
                    .iter()
                    .filter(|split| {
                        split.date > report.key.filed && day.is_none_or(|day| split.date <= day)
                    })
                    .collect()
            })
            .collect();
        View::new(self, count, splits).build()
    }
}

/// Sorts the measures so that each formula comes after its inputs.
fn order(measures: &Measures, resolved: &[Resolved]) -> Vec<usize> {
    fn visit(
        index: usize,
        needs: &[Vec<usize>],
        seen: &mut BTreeSet<usize>,
        order: &mut Vec<usize>,
    ) {
        if seen.insert(index) {
            for &input in &needs[index] {
                visit(input, needs, seen, order);
            }
            order.push(index);
        }
    }
    let needs: Vec<Vec<usize>> = resolved
        .iter()
        .map(|entry| {
            entry
                .measure
                .formula
                .iter()
                .flat_map(|formula| formula.plus.iter().chain(&formula.minus))
                .filter_map(|id| measures.position(id))
                .collect()
        })
        .collect();
    let mut order = Vec::new();
    let mut seen = BTreeSet::new();
    for index in 0..needs.len() {
        visit(index, &needs, &mut seen, &mut order);
    }
    order
}

/// The filings that a column of one statement uses.
#[derive(Clone, Copy, Debug)]
enum Plan {
    /// One filing shows the period.
    Direct(usize, Period),
    /// A longer period of the first filing minus a shorter one of the second.
    Difference(usize, usize, Period),
}

impl Plan {
    fn period(self) -> Period {
        match self {
            Self::Direct(_, period) | Self::Difference(_, _, period) => period,
        }
    }
}

/// A figure, with the filing that gives its basis.
#[derive(Clone, Debug)]
struct Cell {
    figure: Figure,
    filing: Option<usize>,
    /// Periods whose restatement would change the figure.
    slots: Vec<Slot>,
}

impl Cell {
    fn missing(period: Period, reason: Missing) -> Self {
        Self {
            figure: Figure::Missing { period, reason },
            filing: None,
            slots: Vec::new(),
        }
    }
}

/// The filings that were public on one day.
struct View<'s, 'a> {
    source: &'s Standardizer<'a>,
    /// Number of filings that were public.
    count: usize,
    /// Splits after each filing.
    splits: Vec<Vec<&'s Split>>,
    /// What the filings say about the basis of each measure.
    bases: Vec<Basis>,
    assumptions: BTreeSet<Assumption>,
}

impl<'s, 'a> View<'s, 'a> {
    fn new(source: &'s Standardizer<'a>, count: usize, splits: Vec<Vec<&'s Split>>) -> Self {
        let mut view = Self {
            source,
            count,
            splits,
            bases: Vec::new(),
            assumptions: BTreeSet::new(),
        };
        let mut seen: Vec<Vec<Observation>> = vec![Vec::new(); source.measures.len()];
        for (&(measure, slot), readings) in &source.readings {
            for reading in readings.iter().take_while(|reading| reading.filing < count) {
                let factor = view.factor(measure, reading.filing);
                seen[measure].push(Observation {
                    slot,
                    filing: reading.filing,
                    value: reading.value * factor,
                    tolerance: reading.tolerance * factor,
                });
            }
        }
        view.bases = seen.into_iter().map(Basis::new).collect();
        view
    }

    fn build(mut self) -> Standardized {
        let years: BTreeSet<i16> = self
            .reports()
            .flat_map(|(_, report)| report.columns().map(|(_, slot, _)| slot.year))
            .collect();
        let mut columns = Vec::new();
        // Cells before formulas, because the last 12 months are the sum of them.
        let mut quarters: BTreeMap<(i16, u8), (Period, Vec<Cell>)> = BTreeMap::new();
        for year in years {
            for quarter in 1..=4 {
                let slot = Slot::quarter(year, quarter);
                let mut add = |published, span, period, figures| {
                    columns.push(Column {
                        year,
                        span,
                        period,
                        published,
                        figures,
                    });
                };
                if let Some((period, cells)) = self.cells(slot) {
                    let published = self.published(slot, period);
                    let figures = self.finish(period, &cells);
                    add(published, Span::Quarter(quarter), period, figures);
                    quarters.insert((year, quarter), (period, cells));
                }
                // The oldest years have no quarters, because their quarterly reports are not here.
                let whole = if quarter == 4 {
                    self.cells(Slot::to_date(year, 4))
                } else {
                    self.last_year(&quarters, year, quarter)
                };
                if let Some((period, cells)) = whole {
                    let published = self.published(slot, period);
                    let figures = self.finish(period, &cells);
                    if quarter == 4 {
                        let twelve = figures.clone();
                        add(published, Span::LastTwelveMonths(4), period, twelve);
                        add(published, Span::Year, period, figures);
                    } else {
                        add(published, Span::LastTwelveMonths(quarter), period, figures);
                    }
                }
            }
        }
        Standardized {
            columns,
            assumptions: self.assumptions,
        }
    }

    /// Lists the public filings, with the newest first.
    fn reports(&self) -> impl Iterator<Item = (usize, &'s Report<'a>)> + use<'s, 'a> {
        self.source
            .reports
            .iter()
            .enumerate()
            .take(self.count)
            .rev()
    }

    /// Lists what the public filings say about a measure in a period, with the newest first.
    fn readings(
        &self,
        measure: usize,
        slot: Slot,
    ) -> impl Iterator<Item = &'s Reading<'a>> + use<'s, 'a> {
        let count = self.count;
        self.source
            .readings
            .get(&(measure, slot))
            .into_iter()
            .flatten()
            .rev()
            .filter(move |reading| reading.filing < count)
    }

    fn reading(&self, measure: usize, slot: Slot, filing: usize) -> Option<&'s Reading<'a>> {
        self.readings(measure, slot)
            .find(|reading| reading.filing == filing)
    }

    /// Returns the day of the first report of a period.
    fn published(&self, slot: Slot, period: Period) -> Option<Date> {
        let first = self.reports().filter(|(_, report)| {
            report
                .columns()
                .any(|(_, other, _)| (other.year, other.last) == (slot.year, slot.last))
        });
        let day = first.last()?.1.key.filed;
        ((day - period.end).get_days() <= LATEST_REPORT_DAYS).then_some(day)
    }

    /// Finds the filings of each statement and reads all measures. Returns none without any column.
    fn cells(&mut self, slot: Slot) -> Option<(Period, Vec<Cell>)> {
        let plans = Statement::ALL.map(|statement| self.plan(statement, slot));
        // The flows say how long the period is.
        let [income, balance, cash] = plans;
        let period = income.or(cash).or(balance)?.period();
        let cells = (0..self.source.measures.len())
            .map(|measure| {
                let entry = &self.source.measures[measure];
                let plan = match entry.measure.statement {
                    Statement::Income => income,
                    Statement::Balance => balance,
                    Statement::CashFlow => cash,
                };
                if entry.absent {
                    return Cell {
                        figure: Figure::NotApplicable {
                            period,
                            reason: NotApplicable::NoSuchItem,
                        },
                        filing: None,
                        slots: Vec::new(),
                    };
                }
                match plan {
                    Some(plan) => self.cell(measure, slot, plan),
                    None => Cell::missing(period, Missing::NotReported),
                }
            })
            .collect();
        Some((period, cells))
    }

    /// Chooses the filings of a statement for a period: the newest one that has it as a column.
    fn plan(&self, statement: Statement, slot: Slot) -> Option<Plan> {
        let place = if statement == Statement::Balance {
            Slot::quarter(slot.year, slot.last)
        } else {
            slot
        };
        let direct = self.reports().find_map(|(filing, report)| {
            Some(Plan::Direct(filing, report.column(statement, place)?))
        });
        if statement == Statement::Balance || slot.is_year() || slot.last == 1 {
            return direct;
        }
        if slot.last == 4 {
            // An annual report can also give the fourth quarter, but only for some lines.
            return self.difference(statement, slot).or(direct);
        }
        direct.or_else(|| self.difference(statement, slot))
    }

    /// Chooses the two filings of a difference. The best pair has the fewest measures
    /// with a restatement between them. Then it has the most measures on the basis of the newest numbers,
    /// so that the quarters add up to the year that is shown, the most with a proof, and the newest
    /// filings.
    fn difference(&self, statement: Statement, slot: Slot) -> Option<Plan> {
        let mut best = None;
        for (longer, shorter, period) in self.pairs(statement, slot) {
            let (mut changed, mut current, mut safe, mut clear) = (0, 0, 0, 0);
            for (measure, entry) in self.source.measures.iter().enumerate() {
                if entry.measure.statement == statement && entry.measure.kind == Kind::Flow {
                    match self.path(measure, slot, longer, shorter) {
                        Some(Path::Changed) => changed += 1,
                        Some(path) => {
                            safe += 1;
                            clear += usize::from(path == Path::Clear);
                            current +=
                                usize::from(self.is_newest(measure, to_date(slot)[0], longer));
                        }
                        None => {}
                    }
                }
            }
            let score = (Reverse(changed), current, safe, clear, longer, shorter);
            if best.is_none_or(|(known, _)| score > known) {
                best = Some((score, Plan::Difference(longer, shorter, period)));
            }
        }
        best.map(|(_, plan)| plan)
    }

    /// Tells whether no newer filing gives another number for the period.
    fn is_newest(&self, measure: usize, slot: Slot, filing: usize) -> bool {
        let (Some(newest), Some(own)) = (
            self.readings(measure, slot).next(),
            self.reading(measure, slot, filing),
        ) else {
            return false;
        };
        let (factor, against) = (
            self.factor(measure, own.filing),
            self.factor(measure, newest.filing),
        );
        (own.value * factor - newest.value * against).abs()
            <= (own.tolerance * factor).max(newest.tolerance * against)
    }

    /// Lists pairs of filings whose difference is one quarter, with the period of the quarter.
    fn pairs(&self, statement: Statement, slot: Slot) -> Vec<(usize, usize, Period)> {
        let [long, short] = to_date(slot);
        let columns = |slot: Slot| {
            self.reports()
                .filter_map(move |(filing, report)| Some((filing, report.column(statement, slot)?)))
        };
        let mut pairs = Vec::new();
        for (longer, whole) in columns(long) {
            for (shorter, part) in columns(short) {
                if let Some(period) = rest(whole, part) {
                    pairs.push((longer, shorter, period));
                }
            }
        }
        pairs
    }

    /// Tells whether two filings may be subtracted for a measure. Returns none if one has no number.
    fn path(&self, measure: usize, slot: Slot, longer: usize, shorter: usize) -> Option<Path> {
        let [long, short] = to_date(slot);
        let whole = self.reading(measure, long, longer)?;
        let part = self.reading(measure, short, shorter)?;
        let path = self.bases[measure].between(longer, shorter, &[long, short]);
        // Another recipe can be another meaning, so it needs a proof.
        Some(if path == Path::Clear || whole.recipe == part.recipe {
            path
        } else {
            Path::Changed
        })
    }

    /// Reads one measure for one column.
    fn cell(&mut self, measure: usize, slot: Slot, plan: Plan) -> Cell {
        let kind = self.source.measures[measure].measure.kind;
        let period = plan.period();
        let own = if kind == Kind::Balance {
            Slot::quarter(slot.year, slot.last)
        } else {
            slot
        };
        match plan {
            Plan::Direct(filing, _) => self
                .readings(measure, own)
                .find(|reading| reading.filing == filing)
                .or_else(|| {
                    self.readings(measure, own)
                        .find(|reading| reading.apart || self.same_column(slot, reading, filing))
                })
                .map_or_else(
                    || Cell::missing(period, Missing::NotReported),
                    |reading| self.shown(measure, reading),
                ),
            Plan::Difference(longer, _, _) if kind == Kind::Balance => self
                .reading(measure, own, longer)
                .or_else(|| self.readings(measure, own).next())
                .map_or_else(
                    || Cell::missing(period, Missing::NotReported),
                    |reading| self.shown(measure, reading),
                ),
            Plan::Difference(longer, _, _) if kind == Kind::Average => {
                let [long, _] = to_date(slot);
                self.reading(measure, own, longer)
                    .or_else(|| self.readings(measure, own).next())
                    .map_or_else(
                        || {
                            let known = self.readings(measure, long).next().is_some();
                            let reason = if known {
                                Missing::NotDerivable
                            } else {
                                Missing::NotReported
                            };
                            Cell::missing(period, reason)
                        },
                        |reading| self.shown(measure, reading),
                    )
            }
            Plan::Difference(longer, shorter, _) => {
                self.subtract(measure, slot, longer, shorter, period)
            }
        }
    }

    /// Tells whether a filing shows a column with the same numbers as another filing. Then a line that
    /// only one of them has belongs to both.
    fn same_column(&self, slot: Slot, reading: &Reading, filing: usize) -> bool {
        let statement = reading.parts.first().and_then(|part| part.fact.statement);
        let mut equal = 0;
        for (measure, entry) in self.source.measures.iter().enumerate() {
            if statement.is_some_and(|statement| entry.measure.statement != statement) {
                continue;
            }
            let own = if entry.measure.kind == Kind::Balance {
                Slot::quarter(slot.year, slot.last)
            } else {
                slot
            };
            let (Some(one), Some(other)) = (
                self.reading(measure, own, filing),
                self.reading(measure, own, reading.filing),
            ) else {
                continue;
            };
            let (factor, against) = (
                self.factor(measure, one.filing),
                self.factor(measure, other.filing),
            );
            let gap = (one.value * factor - other.value * against).abs();
            if gap > (one.tolerance * factor).max(other.tolerance * against) {
                return false;
            }
            equal += usize::from(!one.value.is_zero());
        }
        equal >= SHARED_NUMBERS
    }

    /// Takes a shorter period from a longer one.
    fn subtract(
        &mut self,
        measure: usize,
        slot: Slot,
        longer: usize,
        shorter: usize,
        period: Period,
    ) -> Cell {
        let statement = self.source.measures[measure].measure.statement;
        let basis = &self.bases[measure];
        let mut pairs = vec![(longer, shorter, period)];
        // Another pair may replace the pair of the column only when it is proved to have its basis.
        pairs.extend(
            self.pairs(statement, slot)
                .into_iter()
                .filter(|&(other, _, _)| {
                    other == longer || basis.between(other, longer, &[]) == Path::Clear
                }),
        );
        let found = pairs
            .iter()
            .filter_map(|&(longer, shorter, period)| {
                let path = self.path(measure, slot, longer, shorter)?;
                Some((path, longer, shorter, period))
            })
            .filter(|(path, ..)| *path != Path::Changed)
            .reduce(|best, next| if next.0 > best.0 { next } else { best });
        let reported = self.reading(measure, slot, longer);
        if found.is_none_or(|(path, ..)| path != Path::Clear)
            && let Some(reading) = reported
        {
            // The report of the year also gives the quarter, on its own basis.
            return self.shown(measure, reading);
        }
        let Some((path, longer, shorter, period)) = found else {
            if let Some(reading) = self
                .readings(measure, slot)
                .find(|reading| basis.between(reading.filing, longer, &[]) == Path::Clear)
            {
                return self.shown(measure, reading);
            }
            let [long, short] = to_date(slot);
            if self.source.measures[measure].measure.none_when_absent
                && let Some(whole) = self.reading(measure, long, longer)
                && self.reading(measure, short, shorter).is_none()
            {
                let inputs = vec![self.shown(measure, whole).figure];
                let id = &self.source.measures[measure].measure.id;
                return Cell {
                    figure: calculate(Formula::Difference, inputs, period, id),
                    filing: Some(longer),
                    slots: vec![long],
                };
            }
            let known = pairs
                .iter()
                .any(|&(longer, shorter, _)| self.path(measure, slot, longer, shorter).is_some());
            return Cell::missing(
                period,
                if known {
                    Missing::BasisChanged
                } else {
                    let sides = [
                        self.reading(measure, long, longer),
                        self.reading(measure, short, shorter),
                    ];
                    incomplete(sides.into_iter().flatten().map(|reading| reading.value))
                },
            );
        };
        let [long, short] = to_date(slot);
        let (Some(whole), Some(part)) = (
            self.reading(measure, long, longer),
            self.reading(measure, short, shorter),
        ) else {
            return Cell::missing(period, Missing::NotReported);
        };
        if path == Path::Unproven {
            self.assume(measure, slot, false, longer, shorter);
        }
        let inputs = vec![
            self.shown(measure, whole).figure,
            self.shown(measure, part).figure,
        ];
        let id = &self.source.measures[measure].measure.id;
        Cell {
            figure: calculate(Formula::Difference, inputs, period, id),
            filing: Some(longer),
            slots: vec![long, short],
        }
    }

    fn assume(
        &mut self,
        measure: usize,
        slot: Slot,
        twelve_months: bool,
        one: usize,
        other: usize,
    ) {
        let name = |filing: usize| self.source.reports[filing].key.accession.clone();
        self.assumptions.insert(Assumption {
            measure,
            year: slot.year,
            quarter: slot.last,
            twelve_months,
            filings: [name(one), name(other)],
        });
    }

    /// Returns the number that brings a value of a filing to the shares of the day.
    fn factor(&self, measure: usize, filing: usize) -> Decimal {
        let ratio = self.splits[filing]
            .iter()
            .fold(Decimal::ONE, |all, split| all * split.ratio);
        match self.source.measures[measure].measure.quantity {
            Quantity::Money => Decimal::ONE,
            Quantity::Shares => ratio,
            Quantity::PerShare => Decimal::ONE / ratio,
        }
    }

    /// Shows a fact, with the correction of its unit if the filing has a mistake.
    fn part(&self, measure: usize, part: &Part) -> Option<Figure> {
        let figure = Figure::reported(part.fact, part.minus)?;
        let entry = &self.source.measures[measure];
        let (Some(factor), Some((_, address))) = (part.correction, &entry.mistaken_unit) else {
            return Some(figure);
        };
        let period = figure.period();
        let given = Figure::Given {
            value: factor.normalize(),
            unit: "ratio".to_owned(),
            period,
            origin: Given::MistakenUnit,
            address: address.clone(),
        };
        let inputs = vec![figure, given];
        Some(calculate(
            Formula::Product,
            inputs,
            period,
            &entry.measure.id,
        ))
    }

    /// Shows the value of one filing, with the splits that came after it.
    fn shown(&self, measure: usize, reading: &Reading) -> Cell {
        let Measure { id, quantity, .. } = &self.source.measures[measure].measure;
        let period = reading.period;
        let mut parts: Vec<Figure> = reading
            .parts
            .iter()
            .filter_map(|part| self.part(measure, part))
            .collect();
        let mut figure = if parts.len() == 1 {
            parts.remove(0)
        } else {
            calculate(Formula::Sum, parts, period, id)
        };
        let splits = &self.splits[reading.filing];
        if !splits.is_empty() && *quantity != Quantity::Money {
            let formula = if *quantity == Quantity::Shares {
                Formula::Product
            } else {
                Formula::Quotient
            };
            let inputs = std::iter::once(figure)
                .chain(splits.iter().map(|split| split.figure()))
                .collect();
            figure = calculate(formula, inputs, period, id);
        }
        Cell {
            figure,
            filing: Some(reading.filing),
            slots: vec![reading.slot],
        }
    }

    /// Adds the four quarters that end with one. Returns none if one of them does not exist.
    fn last_year(
        &mut self,
        quarters: &BTreeMap<(i16, u8), (Period, Vec<Cell>)>,
        year: i16,
        quarter: u8,
    ) -> Option<(Period, Vec<Cell>)> {
        let mut four = Vec::new();
        for back in 0..4 {
            let (year, quarter) = if back < quarter {
                (year, quarter - back)
            } else {
                (year - 1, quarter + 4 - back)
            };
            four.push(quarters.get(&(year, quarter))?);
        }
        let (newest, _) = *four.first()?;
        let (oldest, _) = *four.last()?;
        let period = Period {
            end: newest.end,
            start: oldest.start,
        };
        if !has_length(period, 4) {
            return None;
        }
        let mut cells = Vec::new();
        for (measure, entry) in self.source.measures.iter().enumerate() {
            let mut parts: Vec<&Cell> = four.iter().map(|(_, cells)| &cells[measure]).collect();
            if entry.measure.none_when_absent {
                let known: Vec<&Cell> = four
                    .iter()
                    .filter(|(_, cells)| !self.has_no_line(measure, cells))
                    .map(|(_, cells)| &cells[measure])
                    .collect();
                if !known.is_empty() {
                    parts = known;
                }
            }
            cells.push(match entry.measure.kind {
                Kind::Balance => parts[0].clone(),
                Kind::Average => Cell::missing(period, Missing::NotDerivable),
                Kind::Flow => self.year_of(measure, Slot::quarter(year, quarter), &parts, period),
            });
        }
        Some((period, cells))
    }

    /// Tells whether a quarter has the statement of a measure, but not the measure.
    fn has_no_line(&self, measure: usize, cells: &[Cell]) -> bool {
        let statement = self.source.measures[measure].measure.statement;
        let missing = matches!(
            cells[measure].figure,
            Figure::Missing {
                reason: Missing::NotReported,
                ..
            }
        );
        let mut others = self.source.measures.iter().zip(cells);
        missing
            && others.any(|(entry, cell)| {
                entry.measure.statement == statement && cell.figure.number().is_some()
            })
    }

    /// Adds the quarters of one measure in 12 months, with the newest first.
    fn year_of(&mut self, measure: usize, last: Slot, parts: &[&Cell], period: Period) -> Cell {
        if let Some(&Figure::NotApplicable { reason, .. }) = parts.first().map(|cell| &cell.figure)
        {
            return Cell {
                figure: Figure::NotApplicable { period, reason },
                filing: None,
                slots: Vec::new(),
            };
        }
        let mut reasons = parts.iter().filter_map(|cell| match cell.figure {
            Figure::Missing { reason, .. } => Some(reason),
            _ => None,
        });
        if let Some(first) = reasons.next() {
            let known = std::iter::once(first)
                .chain(reasons)
                .find(|reason| *reason != Missing::NotReported);
            let reason = known.unwrap_or_else(|| {
                let numbers = parts.iter().filter_map(|cell| cell.figure.number());
                incomplete(numbers.map(|(value, _)| value))
            });
            return Cell::missing(period, reason);
        }
        let filings: BTreeSet<usize> = parts.iter().filter_map(|cell| cell.filing).collect();
        let slots: Vec<Slot> = parts
            .iter()
            .flat_map(|cell| cell.slots.iter().copied())
            .collect();
        if let (Some(&oldest), Some(&newest)) = (filings.first(), filings.last()) {
            match self.bases[measure].along(oldest, newest, &slots) {
                Path::Changed => return Cell::missing(period, Missing::BasisChanged),
                Path::Unproven => self.assume(measure, last, true, newest, oldest),
                Path::Clear => {}
            }
        }
        let id = &self.source.measures[measure].measure.id;
        let inputs = parts.iter().rev().map(|cell| cell.figure.clone()).collect();
        Cell {
            figure: calculate(Formula::Sum, inputs, period, id),
            filing: filings.last().copied(),
            slots,
        }
    }

    /// Calculates the measures that no filing reports from the others of the same column.
    fn finish(&self, period: Period, cells: &[Cell]) -> Vec<Figure> {
        let mut figures: Vec<Figure> = cells.iter().map(|cell| cell.figure.clone()).collect();
        for &index in &self.source.order {
            let Measure { id, formula, .. } = &self.source.measures[index].measure;
            let (Some(formula), &Figure::Missing { reason, .. }) = (formula, &figures[index])
            else {
                continue;
            };
            if matches!(reason, Missing::NotReported | Missing::Incomplete) {
                let result = self.combine(formula, &figures, period, id);
                if reason == Missing::NotReported || result.number().is_some() {
                    figures[index] = result;
                }
            }
        }
        figures
    }

    /// Applies a formula to the figures of a column.
    fn combine(
        &self,
        formula: &Combination,
        figures: &[Figure],
        period: Period,
        id: &str,
    ) -> Figure {
        let gather = |ids: &[String]| -> Result<Vec<Figure>, Missing> {
            let mut found = Vec::new();
            for id in ids {
                let figure = self
                    .source
                    .measures
                    .iter()
                    .position(|entry| entry.measure.id == *id)
                    .map(|index| &figures[index]);
                let reason = match figure {
                    Some(figure) if figure.number().is_some() => {
                        found.push(figure.clone());
                        continue;
                    }
                    Some(&Figure::Missing { reason, .. }) => reason,
                    _ => Missing::NotReported,
                };
                if reason != Missing::NotReported || !formula.optional.contains(id) {
                    return Err(reason);
                }
            }
            Ok(found)
        };
        let (plus, minus) = match (gather(&formula.plus), gather(&formula.minus)) {
            (Ok(plus), Ok(minus)) => (plus, minus),
            (Err(reason), _) | (_, Err(reason)) => return Figure::Missing { period, reason },
        };
        // A flow and a balance end on the same day, but only the flow has a start.
        let period = plus.first().map_or(period, Figure::period);
        if minus.is_empty() {
            return calculate(Formula::Sum, plus, period, id);
        }
        let first = if plus.len() == 1 {
            plus
        } else {
            vec![calculate(Formula::Sum, plus, period, id)]
        };
        let inputs = first.into_iter().chain(minus).collect();
        calculate(Formula::Difference, inputs, period, id)
    }
}

/// Says why a number is missing when no period has it, or only some of them. A zero is no number.
fn incomplete(mut numbers: impl Iterator<Item = Decimal>) -> Missing {
    if numbers.any(|value| !value.is_zero()) {
        Missing::Incomplete
    } else {
        Missing::NotReported
    }
}

/// Returns the two periods since the start of the year whose difference is a quarter.
fn to_date(slot: Slot) -> [Slot; 2] {
    [slot.last, slot.last - 1].map(|last| Slot::to_date(slot.year, last))
}

/// Returns the days of a period that a shorter one with the same start leaves, if they are a quarter.
fn rest(whole: Period, part: Period) -> Option<Period> {
    let period = Period {
        end: whole.end,
        start: Some(part.end.checked_add(1.day()).ok()?),
    };
    (whole.start == part.start && has_length(period, 1)).then_some(period)
}

/// Calculates a figure from others. Without a number in each of them, or with different units in a sum,
/// there is no result.
pub(crate) fn calculate(
    formula: Formula,
    inputs: Vec<Figure>,
    period: Period,
    measure: &str,
) -> Figure {
    let missing = Figure::Missing {
        period,
        reason: Missing::NotReported,
    };
    let numbers: Option<Vec<(Decimal, &str)>> = inputs.iter().map(Figure::number).collect();
    let Some((&(first, unit), others)) = numbers.as_deref().and_then(<[_]>::split_first) else {
        return missing;
    };
    let adds = matches!(formula, Formula::Sum | Formula::Difference);
    if adds && others.iter().any(|(_, other)| *other != unit) {
        return missing;
    }
    let value = others
        .iter()
        .try_fold(first, |all, &(number, _)| match formula {
            Formula::Sum => all.checked_add(number),
            Formula::Difference => all.checked_sub(number),
            Formula::Product => all.checked_mul(number),
            Formula::Quotient => all.checked_div(number),
        });
    let Some(value) = value else {
        return missing;
    };
    let value = if adds {
        value
    } else {
        value.round_dp(QUOTIENT_DECIMALS)
    };
    Figure::Calculated {
        value: value.normalize(),
        unit: unit.to_owned(),
        period,
        formula,
        measure: Some(measure.to_owned()),
        inputs,
    }
}

#[cfg(test)]
mod tests;
