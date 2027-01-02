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
use crate::calculate::calculate;
use crate::calendar::{Calendar, Slot, has_length};
use crate::fact::{Fact, Line, Statement};
use crate::figure::{Figure, Formula, Given, Missing, NotApplicable, Note};
use crate::labels::Labels;
use crate::measures::{Combination, Kind, Measure, Measures, Quantity, Resolved};
use crate::period::Period;
use crate::reading::{Part, Reading, Readings, Report, read, rounding};
use crate::split::Split;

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

impl Span {
    /// Returns the 12 months that end with it. A year is them already.
    #[must_use]
    pub fn whole_year(self) -> Self {
        match self {
            Self::Quarter(quarter) => Self::LastTwelveMonths(quarter),
            whole => whole,
        }
    }
}

/// The kind of periods that a table shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Periods {
    /// One quarter in each column.
    Quarters,
    /// One fiscal year in each column.
    Years,
    /// The 12 months until the end of a quarter in each column.
    LastTwelveMonths,
}

impl Periods {
    /// Tells whether a span is of this kind.
    #[must_use]
    pub fn has(self, span: Span) -> bool {
        matches!(
            (self, span),
            (Self::Quarters, Span::Quarter(_))
                | (Self::Years, Span::Year)
                | (Self::LastTwelveMonths, Span::LastTwelveMonths(_))
        )
    }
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

/// The standardized statements of one company, as they were known on one day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Standardized {
    /// All periods, from the oldest to the newest.
    pub columns: Vec<Column>,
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
    labels: Labels<'a>,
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
        let (reports, readings) = read(&resolved, &measures.standards, calendar, facts, lines);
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
            labels: Labels::new(lines),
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
}

impl<'s, 'a> View<'s, 'a> {
    fn new(source: &'s Standardizer<'a>, count: usize, splits: Vec<Vec<&'s Split>>) -> Self {
        let mut view = Self {
            source,
            count,
            splits,
            bases: Vec::new(),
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

    fn build(&self) -> Standardized {
        let years: BTreeSet<i16> = self
            .reports()
            .flat_map(|(_, report)| report.columns().map(|(_, slot, _)| slot.year))
            .collect();
        let mut columns = Vec::new();
        // Cells before formulas, because the last 12 months are the sum of them.
        let mut quarters: BTreeMap<(i16, u8), (Period, Vec<Cell>)> = BTreeMap::new();
        let mut wholes: BTreeMap<(i16, u8), Vec<Cell>> = BTreeMap::new();
        for year in years {
            let mut shown: Vec<Vec<Figure>> = Vec::new();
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
                    let before = quarters.get(&(year - 1, quarter)).map(|(_, cells)| cells);
                    let figures = self.finish(period, &self.against(&cells, before));
                    shown.push(figures.clone());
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
                    let before = wholes.get(&(year - 1, quarter));
                    let mut figures = self.finish(period, &self.against(&cells, before));
                    wholes.insert((year, quarter), cells);
                    if quarter == 4 {
                        if shown.len() == 4 {
                            figures = self.compare(figures, &shown);
                        }
                        let twelve = figures.clone();
                        add(published, Span::LastTwelveMonths(4), period, twelve);
                        add(published, Span::Year, period, figures);
                    } else {
                        add(published, Span::LastTwelveMonths(quarter), period, figures);
                    }
                }
            }
        }
        Standardized { columns }
    }

    /// Marks each number that does not have the basis of the same number a year before.
    fn against(&self, cells: &[Cell], before: Option<&Vec<Cell>>) -> Vec<Cell> {
        let mark = |(measure, cell): (usize, &Cell)| {
            let mut cell = cell.clone();
            let older = before.and_then(|before| before.get(measure));
            let filings = older.and_then(|older| Some((cell.filing?, older.filing?)));
            if let (Some(older), Some((newer, oldest))) = (older, filings) {
                let slots: Vec<Slot> = cell.slots.iter().chain(&older.slots).copied().collect();
                if self.bases[measure].along(newer, oldest, &slots) == Path::Changed {
                    let filings = [newer, oldest].map(|filing| self.name(filing));
                    let by = self.restated_by(measure, &cell, oldest);
                    cell.figure = cell
                        .figure
                        .with_note(Note::YearBeforeDiffers { filings, by });
                }
            }
            cell
        };
        cells.iter().enumerate().map(mark).collect()
    }

    /// Returns how far a number is from the one that an older filing gives for the same period.
    fn restated_by(&self, measure: usize, cell: &Cell, older: usize) -> Option<Decimal> {
        let &[slot] = cell.slots.as_slice() else {
            return None;
        };
        let [new, old] = [cell.filing?, older].map(|filing| {
            let reading = self.reading(measure, slot, filing)?;
            Some(reading.value * self.factor(measure, filing))
        });
        Some((new? - old?).abs())
    }

    /// Marks each number of a year that its four quarters do not add up to.
    fn compare(&self, year: Vec<Figure>, quarters: &[Vec<Figure>]) -> Vec<Figure> {
        let mark = |(measure, figure): (usize, Figure)| {
            let Some((whole, _)) = figure.number() else {
                return figure;
            };
            if self.source.measures[measure].measure.kind != Kind::Flow {
                return figure;
            }
            let parts: Option<Vec<Decimal>> = quarters
                .iter()
                .map(|figures| figures[measure].number().map(|(value, _)| value))
                .collect();
            let Some(parts) = parts else {
                return figure;
            };
            // Each reported number can be half a step away from the exact one.
            let steps: Decimal = quarters
                .iter()
                .map(|figures| step(&figures[measure]))
                .chain([step(&figure)])
                .sum();
            let sum: Decimal = parts.into_iter().sum();
            if (whole - sum).abs() > steps / Decimal::TWO {
                figure.with_note(Note::QuartersDiffer)
            } else {
                figure
            }
        };
        year.into_iter().enumerate().map(mark).collect()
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
    fn cells(&self, slot: Slot) -> Option<(Period, Vec<Cell>)> {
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
            // An annual report of the SEC can also give the fourth quarter, but only for some lines. A report
            // that gives it for every line is read like the other quarters.
            let whole = direct.filter(|plan| match plan {
                Plan::Direct(filing, _) => self.has_whole_quarter(statement, slot, *filing),
                Plan::Difference(..) => false,
            });
            return whole
                .or_else(|| self.difference(statement, slot))
                .or(direct);
        }
        direct.or_else(|| self.difference(statement, slot))
    }

    /// Tells whether a filing gives the last quarter of a year for every line that it gives for the year.
    /// A number that the rules call wrong is still a line of the report.
    fn has_whole_quarter(&self, statement: Statement, slot: Slot, filing: usize) -> bool {
        let [year, _] = to_date(slot);
        let mut lines = 0;
        for (measure, entry) in self.source.measures.iter().enumerate() {
            if entry.measure.statement != statement || self.reading(measure, year, filing).is_none()
            {
                continue;
            }
            let accession = &self.source.reports[filing].key.accession;
            if self.reading(measure, slot, filing).is_none() && !entry.is_wrong(accession, slot) {
                return false;
            }
            lines += 1;
        }
        lines > 0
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
    fn cell(&self, measure: usize, slot: Slot, plan: Plan) -> Cell {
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
        &self,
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
                let periods = self.source.reports[shorter].column(statement, short);
                let note = Note::WithoutLine {
                    periods: periods.into_iter().collect(),
                };
                return Cell {
                    figure: calculate(Formula::Difference, inputs, period, Some(id))
                        .with_note(note),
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
        let inputs = vec![
            self.shown(measure, whole).figure,
            self.shown(measure, part).figure,
        ];
        let id = &self.source.measures[measure].measure.id;
        let mut figure = calculate(Formula::Difference, inputs, period, Some(id));
        if path == Path::Unproven {
            figure = figure.with_note(self.unproven(longer, shorter));
        }
        Cell {
            figure,
            filing: Some(longer),
            slots: vec![long, short],
        }
    }

    /// Says that nothing proves that the numbers of two filings have the same basis.
    fn unproven(&self, newer: usize, older: usize) -> Note {
        Note::Unproven {
            filings: [newer, older].map(|filing| self.name(filing)),
        }
    }

    /// Returns the accession number of a filing.
    fn name(&self, filing: usize) -> String {
        self.source.reports[filing].key.accession.clone()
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
        let entry = &self.source.measures[measure];
        let label = self.source.labels.of(part.fact, entry.measure.statement);
        let figure = Figure::reported(part.fact, part.minus, label)?;
        let (Some(factor), Some((_, address))) = (part.correction, &entry.mistaken_unit) else {
            return Some(figure);
        };
        let period = figure.period();
        let given = Figure::Given {
            value: factor.normalize(),
            unit: "ratio".to_owned(),
            period,
            origin: Given::MistakenUnit,
            address: part.fact.filing.source.opens().then(|| address.clone()),
        };
        let inputs = vec![figure, given];
        Some(calculate(
            Formula::Product,
            inputs,
            period,
            Some(&entry.measure.id),
        ))
    }

    /// Shows the value of one filing, and what other filings say.
    fn shown(&self, measure: usize, reading: &Reading) -> Cell {
        Cell {
            figure: self
                .value_of(measure, reading)
                .with_versions(self.versions(measure, reading)),
            filing: Some(reading.filing),
            slots: vec![reading.slot],
        }
    }

    /// Lists the other values that filings gave for a measure and period, with the oldest first. Rounding
    /// does not make another value.
    fn versions(&self, measure: usize, shown: &Reading) -> Vec<Figure> {
        let scaled = |reading: &Reading| {
            let factor = self.factor(measure, reading.filing);
            (reading.value * factor, reading.tolerance * factor)
        };
        let mut known = vec![scaled(shown)];
        let mut others: Vec<&Reading> = self.readings(measure, shown.slot).collect();
        others.reverse();
        let mut versions = Vec::new();
        for reading in others {
            let (value, tolerance) = scaled(reading);
            if known
                .iter()
                .all(|&(other, step)| (value - other).abs() > tolerance.max(step))
            {
                known.push((value, tolerance));
                versions.push(self.value_of(measure, reading));
            }
        }
        versions
    }

    /// Shows the value of one filing, with the splits that came after it.
    fn value_of(&self, measure: usize, reading: &Reading) -> Figure {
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
            calculate(Formula::Sum, parts, period, Some(id))
        };
        let splits = &self.splits[reading.filing];
        let source = self.source.reports[reading.filing].key.source;
        if !splits.is_empty() && *quantity != Quantity::Money {
            let formula = if *quantity == Quantity::Shares {
                Formula::Product
            } else {
                Formula::Quotient
            };
            let inputs = std::iter::once(figure)
                .chain(splits.iter().map(|split| split.figure(source)))
                .collect();
            figure = calculate(formula, inputs, period, Some(id));
        }
        figure
    }

    /// Adds the four quarters that end with one. Returns none if one of them does not exist.
    fn last_year(
        &self,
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
            let mut without = Vec::new();
            if entry.measure.none_when_absent {
                let (empty, known): (Vec<_>, Vec<_>) = four
                    .iter()
                    .copied()
                    .partition(|(_, cells)| self.has_no_line(measure, cells));
                if !known.is_empty() {
                    parts = known.iter().map(|(_, cells)| &cells[measure]).collect();
                    without = empty.iter().rev().map(|(period, _)| *period).collect();
                }
            }
            cells.push(match entry.measure.kind {
                Kind::Balance => parts[0].clone(),
                Kind::Average => Cell::missing(period, Missing::NotDerivable),
                Kind::Flow => {
                    let mut cell = self.year_of(measure, &parts, period);
                    if !without.is_empty() {
                        cell.figure = cell
                            .figure
                            .with_note(Note::WithoutLine { periods: without });
                    }
                    cell
                }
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
    fn year_of(&self, measure: usize, parts: &[&Cell], period: Period) -> Cell {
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
        let mut note = None;
        if let (Some(&oldest), Some(&newest)) = (filings.first(), filings.last()) {
            match self.bases[measure].along(oldest, newest, &slots) {
                Path::Changed => return Cell::missing(period, Missing::BasisChanged),
                Path::Unproven => note = Some(self.unproven(newest, oldest)),
                Path::Clear => {}
            }
        }
        let id = &self.source.measures[measure].measure.id;
        let inputs = parts.iter().rev().map(|cell| cell.figure.clone()).collect();
        let figure = calculate(Formula::Sum, inputs, period, Some(id));
        Cell {
            figure: match note {
                Some(note) => figure.with_note(note),
                None => figure,
            },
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
                let result = with_basis_of_inputs(self.combine(formula, &figures, period, id));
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
        let mut left_out = Vec::new();
        let mut gather = |ids: &[String]| -> Result<Vec<Figure>, Missing> {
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
                left_out.push(id.clone());
            }
            Ok(found)
        };
        let (plus, minus) = match (gather(&formula.plus), gather(&formula.minus)) {
            (Ok(plus), Ok(minus)) => (plus, minus),
            (Err(reason), _) | (_, Err(reason)) => return Figure::Missing { period, reason },
        };
        // A flow and a balance end on the same day, but only the flow has a start.
        let period = plus.first().map_or(period, Figure::period);
        let note = |figure: Figure| {
            if left_out.is_empty() {
                figure
            } else {
                figure.with_note(Note::LeftOut { measures: left_out })
            }
        };
        if minus.is_empty() {
            return note(calculate(Formula::Sum, plus, period, Some(id)));
        }
        let first = if plus.len() == 1 {
            plus
        } else {
            vec![calculate(Formula::Sum, plus, period, None)]
        };
        let inputs = first.into_iter().chain(minus).collect();
        note(calculate(Formula::Difference, inputs, period, Some(id)))
    }
}

/// Adds the steps of the precision of all reported numbers behind a figure.
fn step(figure: &Figure) -> Decimal {
    match figure {
        Figure::Reported { decimals, .. } => rounding(*decimals),
        Figure::Calculated { inputs, .. } => inputs.iter().map(step).sum(),
        _ => Decimal::ZERO,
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

/// Repeats the note about the year before if inputs of a calculation have it.
fn with_basis_of_inputs(figure: Figure) -> Figure {
    let Figure::Calculated { inputs, .. } = &figure else {
        return figure;
    };
    let mut found = None;
    for note in inputs.iter().flat_map(Figure::notes) {
        if let Note::YearBeforeDiffers { filings, by } = note {
            let (_, all) = found.get_or_insert((filings.clone(), Some(Decimal::ZERO)));
            *all = all.zip(*by).map(|(all, by)| all + by);
        }
    }
    match found {
        Some((filings, by)) => figure.with_note(Note::YearBeforeDiffers { filings, by }),
        None => figure,
    }
}

#[cfg(test)]
mod tests;
