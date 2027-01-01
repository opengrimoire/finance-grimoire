//! A statement as the company wrote it: its own lines, in its own order.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::fact::{Fact, FilingKey, Line, PlaceKind, Statement};
use crate::figure::{Figure, Missing};
use crate::history::{History, digits};
use crate::labels::{clean, member, title};
use crate::period::Period;
use crate::split::Split;

/// Endings of tags that only describe how a statement is built. They are not lines of the document.
const STRUCTURE: [&str; 5] = ["Table", "Axis", "Domain", "Member", "LineItems"];
/// The taxonomy adds this to the label of a heading that the document does not name.
const ABSTRACT_LABEL: &str = "[Abstract]";
/// Part of the axes that divide a number into its first version and the effect of a change.
const RESTATEMENT: &str = "Restatement";
/// A column has at least one of this many of the numbers of the fullest column.
const COLUMN_SHARE: usize = 10;

/// One line of a statement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportedRow {
    /// Text of the line.
    pub label: String,
    /// Level of indentation, from zero.
    pub depth: i32,
    /// The row is a sum of the rows above it.
    pub total: bool,
    /// One figure for each period of the statement. A heading has none.
    pub figures: Vec<Figure>,
}

/// One statement of one filing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportedStatement {
    /// Filing that has the statement.
    pub filing: FilingKey,
    /// Title that the filing gives.
    pub title: String,
    /// Columns, with the newest first.
    pub periods: Vec<Period>,
    /// Lines from top to bottom.
    pub rows: Vec<ReportedRow>,
}

/// Builds every statement of every filing of a company, with the newest filing first.
///
/// The splits only tell which numbers of two filings are the same. The numbers stay as the company wrote them.
#[must_use]
pub fn reported_statements(
    splits: &[Split],
    company: &str,
    facts: &[Fact],
    lines: &[Line],
) -> Vec<(Statement, ReportedStatement)> {
    type Filing<'a> = (Vec<&'a Fact>, Vec<&'a Line>);
    let mut filings: BTreeMap<_, Filing<'_>> = BTreeMap::new();
    for line in lines {
        filings
            .entry(newest_first(&line.filing))
            .or_default()
            .1
            .push(line);
    }
    for fact in facts {
        if let Some((facts, _)) = filings.get_mut(&newest_first(&fact.filing)) {
            facts.push(fact);
        }
    }
    let splits = splits
        .iter()
        .filter(|split| split.company == company)
        .collect();
    let history = History::new(splits, facts, lines);
    filings
        .values()
        .flat_map(|(facts, lines)| {
            Statement::ALL
                .into_iter()
                .filter_map(|name| Some((name, reported_statement(facts, lines, name, &history)?)))
        })
        .collect()
}

fn newest_first(filing: &FilingKey) -> Reverse<(Date, &str)> {
    Reverse((filing.filed, &filing.accession))
}

/// Builds a statement of the filing that all the facts and lines belong to. Returns none if the filing
/// does not have it.
fn reported_statement(
    facts: &[&Fact],
    lines: &[&Line],
    statement: Statement,
    history: &History<'_>,
) -> Option<ReportedStatement> {
    let mut lines: Vec<&Line> = lines
        .iter()
        .copied()
        .filter(|line| line.statement == Some(statement))
        .collect();
    lines.sort_by(|a, b| (&a.role, a.position).cmp(&(&b.role, b.position)));
    let first = *lines.first()?;
    lines.retain(|line| line.role == first.role);
    // The lines say what belongs to the statement. The place of a number can be elsewhere or unknown.
    let tags: BTreeSet<(&str, &str)> = lines
        .iter()
        .filter(|line| !line.heading)
        .map(|line| (line.namespace.as_str(), line.tag.as_str()))
        .collect();
    let mut facts: Vec<&Fact> = facts
        .iter()
        .copied()
        .filter(|fact| tags.contains(&(fact.namespace.as_str(), fact.tag.as_str())))
        .collect();
    // A note can repeat a number of the statement, sometimes rounded. The one in the statement goes first.
    facts.sort_by_key(|fact| (fact.statement != Some(statement), Reverse(digits(fact))));
    let periods = columns(&facts, statement);
    let table = Table {
        statement,
        history,
        members: member_lines(&lines),
        facts,
        periods,
    };
    let mut rows = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !is_structure(line) && !is_root(line) && table.has(line, &lines[index + 1..]) {
            let same =
                |other: &&&Line| (&other.namespace, &other.tag) == (&line.namespace, &line.tag);
            let turn = if lines[index + 1..].iter().any(|later| same(&later)) {
                Turn::Opening
            } else if lines[..index].iter().any(|earlier| same(&earlier)) {
                Turn::Closing
            } else {
                Turn::Only
            };
            table.add(line, turn, &mut rows);
        }
    }
    let margin = rows.iter().map(|row| row.depth).min().unwrap_or(0);
    for row in &mut rows {
        row.depth -= margin;
    }
    Some(ReportedStatement {
        filing: first.filing.clone(),
        title: title(&first.title).to_owned(),
        periods: table.periods,
        rows,
    })
}

/// Place of a line among the lines with the same tag.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// No other line has the tag.
    Only,
    /// Another one comes later, as for the cash at the start of a year.
    Opening,
    /// The last one.
    Closing,
}

/// Rows of a statement that its lines are matched with.
struct Table<'a> {
    statement: Statement,
    history: &'a History<'a>,
    facts: Vec<&'a Fact>,
    periods: Vec<Period>,
    members: Vec<&'a Line>,
}

impl Table<'_> {
    /// Tells whether the document has a line. A company can leave a line of an earlier filing in its
    /// list, and one list can have the lines of a subsidiary. A heading needs one line below it.
    fn has(&self, line: &Line, next: &[&Line]) -> bool {
        if line.heading {
            let mut below = next
                .iter()
                .take_while(|other| other.depth > line.depth)
                .filter(|other| !other.heading)
                .peekable();
            return below.peek().is_none() || below.any(|other| self.has(other, &[]));
        }
        self.facts
            .iter()
            .filter(|fact| fact.tag == line.tag && fact.namespace == line.namespace)
            .any(|fact| {
                fact.dimensions.is_empty()
                    || self
                        .members
                        .iter()
                        .any(|member| is_part(fact, Some(member)))
            })
    }

    /// Adds the rows of one line. A line that the statement divides, for example sales by products and
    /// services, gets one row for each part before its total. A line without a total has only its parts,
    /// and a line with one part and no total is that part.
    fn add(&self, line: &Line, turn: Turn, rows: &mut Vec<ReportedRow>) {
        if line.heading {
            rows.push(heading(line));
            return;
        }
        let parts: Vec<ReportedRow> = self
            .members
            .iter()
            .filter_map(|member| {
                let figures = self.figures(line, Some(member), turn);
                figures.iter().any(is_reported).then(|| ReportedRow {
                    label: clean(&member.label),
                    depth: line.depth + 1,
                    total: false,
                    figures,
                })
            })
            .collect();
        let total = ReportedRow {
            label: clean(&line.label),
            depth: line.depth,
            total: line.total,
            figures: self.figures(line, None, turn),
        };
        if parts.is_empty() {
            rows.push(total);
            return;
        }
        let whole = total.figures.iter().any(is_reported);
        if !whole && parts.len() == 1 && !self.is_restated(line) {
            rows.extend(parts.into_iter().map(|part| ReportedRow {
                figures: part.figures,
                ..total.clone()
            }));
            return;
        }
        rows.push(heading(line));
        rows.extend(parts);
        if whole {
            rows.push(total);
        }
    }

    /// Tells whether a line has the effect of a correction or of a new rule apart from its number.
    fn is_restated(&self, line: &Line) -> bool {
        self.facts
            .iter()
            .filter(|fact| fact.tag == line.tag && fact.namespace == line.namespace)
            .any(|fact| fact.dimensions.contains(RESTATEMENT))
    }

    /// Finds the number of a line for each period. When a line repeats, as cash does at the start and
    /// at the end of a cash flow statement, all but the last one show the opening balance.
    fn figures(&self, line: &Line, part: Option<&Line>, turn: Turn) -> Vec<Figure> {
        let label = clean(&part.unwrap_or(line).label);
        self.periods
            .iter()
            .map(|&period| {
                let moment = if turn == Turn::Opening {
                    period.opening()
                } else {
                    Some(period.closing())
                };
                let mut facts = self
                    .facts
                    .iter()
                    .filter(|fact| fact.tag == line.tag && fact.namespace == line.namespace)
                    .filter(|fact| is_part(fact, part))
                    .filter(|fact| [Some(period), moment].contains(&Some(Period::of(fact))))
                    .filter(|fact| fact.value.is_some());
                let first = facts.next();
                // The closing balance of a year is also the opening balance of the next one. The
                // document has it in both lines.
                let fact = first.filter(|_| turn == Turn::Closing).and_then(|first| {
                    facts.rfind(|fact| {
                        fact.value == first.value && fact.statement == first.statement
                    })
                });
                fact.or(first)
                    .and_then(|fact| {
                        let others = self.history.others(fact, line, self.statement);
                        let figure = Figure::reported(fact, line.negated, Some(label.clone()));
                        Some(figure?.with_versions(others))
                    })
                    .unwrap_or(Figure::Missing {
                        period,
                        reason: Missing::NotReported,
                    })
            })
            .collect()
    }
}

/// Lists the periods of a statement. A range wins over a moment, because a cash flow statement also
/// has balances.
fn columns(facts: &[&Fact], statement: Statement) -> Vec<Period> {
    let whole: Vec<&Fact> = facts
        .iter()
        .copied()
        .filter(|fact| fact.dimensions.is_empty() && fact.value.is_some())
        .collect();
    let ranges = whole.iter().any(|fact| fact.period_start.is_some());
    let mut tags: BTreeMap<Period, BTreeSet<&str>> = BTreeMap::new();
    let mut shown: BTreeMap<Period, usize> = BTreeMap::new();
    for fact in whole {
        let period = Period::of(fact);
        if period.start.is_some() == ranges {
            tags.entry(period).or_default().insert(&fact.tag);
            if fact.statement == Some(statement) {
                *shown.entry(period).or_default() += 1;
            }
        }
    }
    // A document that marks its numbers says which periods its statement shows. One number with a wrong
    // period is not a column. In an older document some columns may have no known place. They have most
    // lines and the length of a known one, while a period of a note has only a few lines.
    let marked = facts
        .iter()
        .any(|fact| fact.place.kind == PlaceKind::Inline);
    let fullest = shown.values().copied().max().unwrap_or(0);
    shown.retain(|_, count| *count * COLUMN_SHARE >= fullest);
    let most = tags.values().map(BTreeSet::len).max().unwrap_or(0);
    tags.into_iter()
        .rev()
        .filter(|(period, tags)| {
            shown.contains_key(period)
                || (tags.len() * 2 >= most
                    && (shown.is_empty()
                        || (!marked && shown.keys().any(|known| known.is_as_long_as(*period)))))
        })
        .map(|(period, _)| period)
        .collect()
}

fn member_lines<'a>(lines: &[&'a Line]) -> Vec<&'a Line> {
    lines
        .iter()
        .copied()
        .filter(|line| line.tag.ends_with("Member"))
        .collect()
}

fn is_structure(line: &Line) -> bool {
    line.heading && STRUCTURE.iter().any(|ending| line.tag.ends_with(ending))
}

/// Tells whether a line is only the name of the statement in the taxonomy.
fn is_root(line: &Line) -> bool {
    line.heading && line.depth == 0 && line.label.ends_with(ABSTRACT_LABEL)
}

fn is_reported(figure: &Figure) -> bool {
    matches!(figure, Figure::Reported { .. })
}

/// Tells whether a fact is about one member and nothing narrower, or about the whole company.
fn is_part(fact: &Fact, part: Option<&Line>) -> bool {
    let Some(line) = part else {
        return fact.dimensions.is_empty();
    };
    member(&fact.dimensions) == Some(line.tag.as_str())
}

fn heading(line: &Line) -> ReportedRow {
    ReportedRow {
        label: clean(&line.label),
        depth: line.depth,
        total: false,
        figures: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, date};
    use rust_decimal::Decimal;

    use super::*;
    use crate::fact::{Place, PlaceKind};

    const FILING: &str = "0000000001-26-000001";

    fn filing() -> FilingKey {
        FilingKey {
            source: crate::fact::Source::Sec,
            cik: Some(1),
            accession: FILING.to_owned(),
            form: "10-K".to_owned(),
            filed: date(2026, 2, 1),
        }
    }

    fn fact(tag: &str, start: Option<Date>, end: Date, value: i64, dimensions: &str) -> Fact {
        Fact {
            filing: filing(),
            standard: "us-gaap".to_owned(),
            namespace: "us-gaap".to_owned(),
            tag: tag.to_owned(),
            dimensions: dimensions.to_owned(),
            unit: Some("USD".to_owned()),
            period_start: start,
            period_end: end,
            value: Some(Decimal::from(value)),
            text: None,
            decimals: Some(-6),
            scale: 6,
            statement: Some(Statement::CashFlow),
            place: Place {
                kind: PlaceKind::Inline,
                accession: FILING.to_owned(),
                document: "a.htm".to_owned(),
                anchor: Some("f-1".to_owned()),
            },
        }
    }

    fn line(position: i32, depth: i32, tag: &str, label: &str, heading: bool) -> Line {
        Line {
            filing: filing(),
            role: "cash".to_owned(),
            title: "Cash flows".to_owned(),
            statement: Some(Statement::CashFlow),
            position,
            depth,
            namespace: "us-gaap".to_owned(),
            tag: tag.to_owned(),
            label: label.to_owned(),
            heading,
            negated: false,
            total: false,
        }
    }

    fn build(statement: Statement, facts: &[Fact], lines: &[Line]) -> Option<ReportedStatement> {
        reported_statements(&[], "acme", facts, lines)
            .into_iter()
            .find_map(|(name, shown)| (name == statement).then_some(shown))
    }

    fn values(row: &ReportedRow) -> Vec<Option<i64>> {
        row.figures
            .iter()
            .map(|figure| match figure {
                Figure::Reported { value, .. } => {
                    Some(i64::try_from(*value).expect("a small number"))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn balances_open_and_close_a_period() {
        let year = |year| (Some(date(year, 1, 1)), date(year, 12, 31));
        let facts = [
            fact("Cash", None, date(2023, 12, 31), 5, ""),
            fact("Cash", None, date(2024, 12, 31), 7, ""),
            fact("Cash", None, date(2025, 12, 31), 4, ""),
            fact("Change", year(2024).0, year(2024).1, 2, ""),
            fact("Change", year(2025).0, year(2025).1, -3, ""),
        ];
        let mut change = line(3, 1, "Change", "Decrease", false);
        change.negated = true;
        let lines = [
            line(4, 1, "Cash", "End", false),
            change,
            line(2, 1, "Cash", "Beginning", false),
            line(1, 0, "CashAbstract", "Cash [Abstract]", true),
        ];
        let shown = build(Statement::CashFlow, &facts, &lines).expect("a statement");
        assert_eq!(
            shown
                .periods
                .iter()
                .map(|period| period.end.year())
                .collect::<Vec<_>>(),
            [2025, 2024]
        );
        let rows: Vec<_> = shown
            .rows
            .iter()
            .map(|row| (row.label.as_str(), row.depth, values(row)))
            .collect();
        assert_eq!(
            rows,
            [
                ("Beginning", 0, vec![Some(7), Some(5)]),
                ("Decrease", 0, vec![Some(3), Some(-2)]),
                ("End", 0, vec![Some(4), Some(7)]),
            ]
        );
        assert_eq!(build(Statement::Income, &facts, &lines), None);
    }

    #[test]
    fn a_label_loses_only_its_unit() {
        for (label, shown) in [
            ("Basic (in dollars per share)", "Basic"),
            ("Diluted (in shares)", "Diluted"),
            ("Basic (USD per share)", "Basic"),
            ("Net income (loss)", "Net income (loss)"),
            ("Losses (in excess of basis)", "Losses (in excess of basis)"),
            ("Other", "Other"),
        ] {
            assert_eq!(clean(label), shown);
        }
    }

    #[test]
    fn a_number_without_a_known_cell_is_still_in_its_statement() {
        let year = |year| (Some(date(year, 1, 1)), date(year, 12, 31));
        let old = |tag, period: (Option<Date>, Date), value, statement| {
            let mut fact = fact(tag, period.0, period.1, value, "");
            fact.statement = statement;
            fact.place.kind = PlaceKind::Statement;
            fact
        };
        let mut rounded = old("Sales", year(2016), 1000, None);
        rounded.decimals = Some(-9);
        let cash = Some(Statement::CashFlow);
        let facts = [
            rounded,
            old("Sales", year(2016), 1003, None),
            old("Income", year(2016), 5, Some(Statement::Income)),
            old("Paid", year(2016), 4, cash),
            old("Sales", year(2015), 900, None),
            old("Income", year(2015), 3, None),
            old(
                "Income",
                (Some(date(2016, 10, 1)), date(2016, 12, 31)),
                1,
                None,
            ),
        ];
        let lines = ["Sales", "Income", "Paid"]
            .iter()
            .zip(0..)
            .map(|(tag, position)| line(position, 0, tag, tag, false))
            .collect::<Vec<_>>();
        let shown = build(Statement::CashFlow, &facts, &lines).expect("a statement");
        let rows: Vec<_> = shown.rows.iter().map(values).collect();
        assert_eq!(
            rows,
            [
                vec![Some(1003), Some(900)],
                vec![Some(5), Some(3)],
                vec![Some(4), None],
            ]
        );
    }

    #[test]
    fn a_number_knows_what_other_filings_say() {
        let of = |accession: &str, filed: Date, value| {
            let mut other = fact(
                "Sales",
                Some(date(2025, 1, 1)),
                date(2025, 12, 31),
                value,
                "",
            );
            accession.clone_into(&mut other.filing.accession);
            other.namespace = format!("http://fasb.org/us-gaap/{}", filed.year());
            other.filing.filed = filed;
            other
        };
        let mut rounded = of(FILING, date(2026, 2, 1), 5_000_000);
        rounded.statement = None;
        let mut quarter = of("last", date(2028, 2, 1), 1);
        quarter.period_start = Some(date(2025, 10, 1));
        let mut note = of("last", date(2028, 2, 1), 3_000_000);
        note.statement = None;
        let facts = [
            of(FILING, date(2026, 2, 1), 5_100_000),
            rounded,
            of("same", date(2026, 5, 1), 5_100_001),
            of("later", date(2027, 2, 1), 7_000_000),
            quarter,
            of("last", date(2028, 2, 1), 7_000_000),
            note,
        ];
        let mut other = line(1, 0, "Sales", "Net sales", false);
        other.filing = facts[3].filing.clone();
        other.namespace.clone_from(&facts[3].namespace);
        let mut own = line(1, 0, "Sales", "Sales", false);
        own.namespace.clone_from(&facts[0].namespace);
        let lines = [own, other];
        let shown = reported_statements(&[], "acme", &facts, &lines);
        let found: Vec<_> = shown
            .iter()
            .map(|(_, one)| {
                let figure = &one.rows[0].figures[0];
                let others = figure.versions().iter().map(|other| match other {
                    Figure::Reported { value, source, .. } => {
                        (value.to_string(), source.label.as_deref())
                    }
                    _ => panic!("a version is a reported number"),
                });
                (one.filing.accession.as_str(), others.collect::<Vec<_>>())
            })
            .collect();
        assert_eq!(
            found,
            [
                ("later", vec![("5100000".to_owned(), Some("Sales"))]),
                (FILING, vec![("7000000".to_owned(), Some("Net sales"))]),
            ]
        );
    }

    #[test]
    fn a_split_does_not_make_another_version() {
        let split = Split {
            company: "acme".to_owned(),
            date: date(2026, 7, 1),
            ratio: Decimal::TEN,
            filing: String::new(),
        };
        let of = |tag: &str, unit: &str, accession: &str, filed: Date, value: Decimal| {
            let mut one = fact(tag, Some(date(2025, 1, 1)), date(2025, 12, 31), 0, "");
            accession.clone_into(&mut one.filing.accession);
            one.filing.filed = filed;
            one.unit = Some(unit.to_owned());
            one.value = Some(value);
            one.decimals = Some(if unit == "shares" { 0 } else { 2 });
            one
        };
        let (before, after) = (date(2026, 2, 1), date(2027, 2, 1));
        let facts = [
            of(
                "Basic",
                "USD/shares",
                FILING,
                before,
                Decimal::new(1_225, 2),
            ),
            of("Basic", "USD/shares", "later", after, Decimal::new(122, 2)),
            of("Shares", "shares", FILING, before, Decimal::new(400, 0)),
            of("Shares", "shares", "later", after, Decimal::new(4_000, 0)),
            of("Paid", "USD/shares", FILING, before, Decimal::new(500, 2)),
            of("Paid", "USD/shares", "later", after, Decimal::new(500, 2)),
        ];
        let lines: Vec<Line> = ["Basic", "Shares", "Paid"]
            .iter()
            .zip(0..)
            .map(|(tag, position)| line(position, 0, tag, tag, false))
            .collect();
        let versions = |splits: &[Split]| -> Vec<usize> {
            let shown = reported_statements(splits, "acme", &facts, &lines);
            let rows = &shown[0].1.rows;
            rows.iter()
                .map(|row| row.figures[0].versions().len())
                .collect()
        };
        assert_eq!(versions(&[]), [1, 1, 0]);
        assert_eq!(versions(std::slice::from_ref(&split)), [0, 0, 1]);
        let other = Split {
            company: "other".to_owned(),
            ..split
        };
        assert_eq!(versions(&[other]), [1, 1, 0]);
    }

    #[test]
    fn a_line_without_a_total_has_only_its_parts() {
        let (start, end) = (Some(date(2025, 1, 1)), date(2025, 12, 31));
        let of = |tag, value, member: &str| {
            fact(
                tag,
                start,
                end,
                value,
                &format!("srt:ProductAxis=x:{member}Member"),
            )
        };
        let mut change = fact("Rent", start, end, 2, "");
        change.dimensions = "srt:RestatementAxis=x:NewRuleMember".to_owned();
        let facts = [
            fact("Income", start, end, 9, ""),
            of("Deferred", 6, "Air"),
            of("Deferred", 3, "Points"),
            of("Leases", 4, "Air"),
            change,
        ];
        let lines = [
            line(1, 1, "AirMember", "Air", true),
            line(2, 1, "PointsMember", "Points", true),
            line(3, 1, "NewRuleMember", "New rule", true),
            line(4, 1, "Income", "Income", false),
            line(5, 1, "Deferred", "Deferred revenue", false),
            line(6, 1, "Leases", "Leased planes", false),
            line(7, 1, "Rent", "Rent", false),
        ];
        let shown = build(Statement::CashFlow, &facts, &lines).expect("a statement");
        let rows: Vec<_> = shown
            .rows
            .iter()
            .map(|row| (row.label.as_str(), row.depth, values(row)))
            .collect();
        assert_eq!(
            rows,
            [
                ("Income", 0, vec![Some(9)]),
                ("Deferred revenue", 0, vec![]),
                ("Air", 1, vec![Some(6)]),
                ("Points", 1, vec![Some(3)]),
                ("Leased planes", 0, vec![Some(4)]),
                ("Rent", 0, vec![]),
                ("New rule", 1, vec![Some(2)]),
            ]
        );
    }

    #[test]
    fn a_line_that_the_filing_does_not_use_is_left_out() {
        let (start, end) = (Some(date(2025, 1, 1)), date(2025, 12, 31));
        let mut empty = fact("Dash", start, end, 0, "");
        empty.value = None;
        let facts = [fact("Income", start, end, 9, ""), empty];
        let lines = [
            line(1, 1, "IncomeAbstract", "Income and more", true),
            line(2, 2, "Income", "Income", false),
            line(3, 2, "Dash", "Contingencies", false),
            line(4, 1, "OldAbstract", "Old lines", true),
            line(5, 2, "Old", "Old line", false),
            line(6, 1, "Alone", "A heading alone", true),
        ];
        let shown = build(Statement::CashFlow, &facts, &lines).expect("a statement");
        let labels: Vec<_> = shown.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Income and more",
                "Income",
                "Contingencies",
                "A heading alone"
            ]
        );
    }

    #[test]
    fn the_closing_balance_leads_to_the_last_line() {
        let year = |year| (Some(date(year, 1, 1)), date(year, 12, 31));
        let cash = |at: Date, value, anchor: &str| {
            let mut fact = fact("Cash", None, at, value, "");
            fact.place.anchor = Some(anchor.to_owned());
            fact
        };
        let facts = [
            cash(date(2024, 12, 31), 7, "open-2025"),
            cash(date(2023, 12, 31), 5, "open-2024"),
            fact("Change", year(2024).0, year(2024).1, 2, ""),
            fact("Change", year(2025).0, year(2025).1, -3, ""),
            cash(date(2025, 12, 31), 4, "close-2025"),
            cash(date(2024, 12, 31), 7, "close-2024"),
        ];
        let lines = [
            line(1, 1, "Cash", "Beginning", false),
            line(2, 1, "Change", "Change", false),
            line(3, 1, "Cash", "End", false),
        ];
        let shown = build(Statement::CashFlow, &facts, &lines).expect("a statement");
        let anchors = |row: &ReportedRow| -> Vec<Option<String>> {
            row.figures
                .iter()
                .map(|figure| match figure {
                    Figure::Reported { source, .. } => source.place.anchor.clone(),
                    _ => None,
                })
                .collect()
        };
        let text = |name: &str| Some(name.to_owned());
        assert_eq!(
            anchors(&shown.rows[0]),
            [text("open-2025"), text("open-2024")]
        );
        assert_eq!(
            anchors(&shown.rows[2]),
            [text("close-2025"), text("close-2024")]
        );
    }

    #[test]
    fn one_number_with_another_period_is_not_a_column() {
        let year = |year| (Some(date(year, 1, 1)), date(year, 12, 31));
        let tags: Vec<String> = (0..12).map(|number| format!("Line{number}")).collect();
        let mut facts: Vec<Fact> = tags
            .iter()
            .map(|tag| fact(tag, year(2025).0, year(2025).1, 1, ""))
            .collect();
        facts.push(fact("Line3", year(2025).0, date(2025, 9, 30), 1, ""));
        let lines: Vec<Line> = tags
            .iter()
            .zip(0..)
            .map(|(tag, position)| line(position, 0, tag, tag, false))
            .collect();
        let shown = build(Statement::CashFlow, &facts, &lines).expect("a statement");
        assert_eq!(shown.periods.len(), 1);
    }

    #[test]
    fn a_title_loses_the_number_of_its_page() {
        for (text, shown) in [
            ("9952151 - Statement - Balance sheets", "Balance sheets"),
            ("Income - net - by year", "Income - net - by year"),
            ("Cash flows", "Cash flows"),
        ] {
            assert_eq!(title(text), shown);
        }
    }

    #[test]
    fn parts_come_before_their_total() {
        let (start, end) = (Some(date(2025, 1, 1)), date(2025, 12, 31));
        let facts = [
            fact("Sales", start, end, 10, ""),
            fact(
                "Sales",
                start,
                end,
                6,
                "srt:ProductAxis=us-gaap:ProductMember",
            ),
            fact(
                "Sales",
                start,
                end,
                1,
                "srt:ProductAxis=us-gaap:ProductMember|x:Area=x:EastMember",
            ),
        ];
        let lines = [
            line(0, 0, "SalesAbstract", "Sales [Abstract]", true),
            line(1, 1, "SalesTable", "Sales [Table]", true),
            line(2, 2, "ProductMember", "Products", true),
            line(3, 2, "SalesLineItems", "Sales [Line Items]", true),
            line(4, 3, "Sales", "Net sales", false),
        ];
        let shown = build(Statement::CashFlow, &facts, &lines).expect("a statement");
        let rows: Vec<_> = shown
            .rows
            .iter()
            .map(|row| (row.label.as_str(), row.depth, values(row)))
            .collect();
        assert_eq!(
            rows,
            [
                ("Net sales", 0, vec![]),
                ("Products", 1, vec![Some(6)]),
                ("Net sales", 0, vec![Some(10)]),
            ]
        );
    }
}
