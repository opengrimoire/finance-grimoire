//! A statement as the company wrote it: its own lines, in its own order.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::fact::{Fact, FilingKey, Line, PlaceKind, Statement};
use crate::figure::{Figure, Missing};
use crate::period::Period;

/// Endings of tags that only describe how a statement is built. They are not lines of the document.
const STRUCTURE: [&str; 5] = ["Table", "Axis", "Domain", "Member", "LineItems"];
/// The taxonomy adds this to the label of a heading that the document does not name.
const ABSTRACT_LABEL: &str = "[Abstract]";
/// Words of the unit that a company adds to a label, for example "(in dollars per share)".
const UNIT_WORDS: [&str; 9] = [
    "in",
    "per",
    "share",
    "shares",
    "dollars",
    "usd",
    "$",
    "thousands",
    "millions",
];

/// One line of a statement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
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

/// Builds a statement of a filing. Returns none if the filing does not have it.
#[must_use]
pub fn reported_statement(
    facts: &[Fact],
    lines: &[Line],
    accession: &str,
    statement: Statement,
) -> Option<ReportedStatement> {
    let mut lines: Vec<&Line> = lines
        .iter()
        .filter(|line| line.filing.accession == accession && line.statement == Some(statement))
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
        .filter(|fact| {
            fact.filing.accession == accession
                && tags.contains(&(fact.namespace.as_str(), fact.tag.as_str()))
        })
        .collect();
    // A note can repeat a number of the statement, sometimes rounded. The one in the statement goes first.
    facts.sort_by_key(|fact| {
        let digits = fact.decimals.unwrap_or(i32::MAX);
        (fact.statement != Some(statement), Reverse(digits))
    });
    let periods = columns(&facts, statement);
    let table = Table {
        members: members(&lines),
        facts,
        periods,
    };
    let mut rows = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !is_structure(line) && !is_root(line) {
            let repeats = lines[index + 1..]
                .iter()
                .any(|later| (&later.namespace, &later.tag) == (&line.namespace, &line.tag));
            table.add(line, repeats, &mut rows);
        }
    }
    let margin = rows.iter().map(|row| row.depth).min().unwrap_or(0);
    for row in &mut rows {
        row.depth -= margin;
    }
    Some(ReportedStatement {
        filing: first.filing.clone(),
        title: first.title.clone(),
        periods: table.periods,
        rows,
    })
}

/// Rows of a statement that its lines are matched with.
struct Table<'a> {
    facts: Vec<&'a Fact>,
    periods: Vec<Period>,
    members: Vec<&'a Line>,
}

impl Table<'_> {
    /// Adds the rows of one line. A line that the statement divides, for example sales by products and
    /// services, gets one row for each part before its total.
    fn add(&self, line: &Line, repeats: bool, rows: &mut Vec<ReportedRow>) {
        if line.heading {
            rows.push(heading(line));
            return;
        }
        let parts: Vec<ReportedRow> = self
            .members
            .iter()
            .filter_map(|member| {
                let figures = self.figures(line, Some(member), repeats);
                figures.iter().any(is_reported).then(|| ReportedRow {
                    label: clean(&member.label),
                    depth: line.depth + 1,
                    total: false,
                    figures,
                })
            })
            .collect();
        if !parts.is_empty() {
            rows.push(heading(line));
            rows.extend(parts);
        }
        rows.push(ReportedRow {
            label: clean(&line.label),
            depth: line.depth,
            total: line.total,
            figures: self.figures(line, None, repeats),
        });
    }

    /// Finds the number of a line for each period. When a line repeats, as cash does at the start and
    /// at the end of a cash flow statement, all but the last one show the opening balance.
    fn figures(&self, line: &Line, member: Option<&Line>, repeats: bool) -> Vec<Figure> {
        self.periods
            .iter()
            .map(|&period| {
                let moment = if repeats {
                    period.opening()
                } else {
                    Some(period.closing())
                };
                self.facts
                    .iter()
                    .filter(|fact| fact.tag == line.tag && fact.namespace == line.namespace)
                    .filter(|fact| is_part(fact, member))
                    .filter(|fact| [Some(period), moment].contains(&Some(Period::of(fact))))
                    .find_map(|fact| Figure::reported(fact, line.negated))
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
    let mut shown = BTreeSet::new();
    for fact in whole {
        let period = Period::of(fact);
        if period.start.is_some() == ranges {
            tags.entry(period).or_default().insert(&fact.tag);
            if fact.statement == Some(statement) {
                shown.insert(period);
            }
        }
    }
    // A document that marks its numbers says which periods its statement shows. In an older one some
    // columns may have no known place. They have most lines, while a period of a note has only a few.
    let marked = facts
        .iter()
        .any(|fact| fact.place.kind == PlaceKind::Inline);
    let most = tags.values().map(BTreeSet::len).max().unwrap_or(0);
    tags.into_iter()
        .rev()
        .filter(|(period, tags)| {
            shown.contains(period) || ((!marked || shown.is_empty()) && tags.len() * 2 >= most)
        })
        .map(|(period, _)| period)
        .collect()
}

fn members<'a>(lines: &[&'a Line]) -> Vec<&'a Line> {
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
fn is_part(fact: &Fact, member: Option<&Line>) -> bool {
    let Some(member) = member else {
        return fact.dimensions.is_empty();
    };
    !fact.dimensions.contains('|')
        && fact.dimensions.split_once('=').is_some_and(|(_, name)| {
            name.rsplit_once(':').map_or(name, |(_, local)| local) == member.tag
        })
}

fn heading(line: &Line) -> ReportedRow {
    ReportedRow {
        label: clean(line.label.trim_end_matches(ABSTRACT_LABEL)),
        depth: line.depth,
        total: false,
        figures: Vec::new(),
    }
}

/// Removes the unit at the end of a label. The number and the table already show it.
fn clean(label: &str) -> String {
    let label = label.trim_end();
    let text = label
        .strip_suffix(')')
        .and_then(|open| open.rsplit_once('('))
        .filter(|(text, unit)| {
            !text.trim().is_empty()
                && unit
                    .split_whitespace()
                    .all(|word| UNIT_WORDS.contains(&word.to_lowercase().as_str()))
        })
        .map_or(label, |(text, _)| text);
    text.trim_end().to_owned()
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
            cik: 1,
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
        let shown =
            reported_statement(&facts, &lines, FILING, Statement::CashFlow).expect("a statement");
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
        assert_eq!(
            reported_statement(&facts, &lines, FILING, Statement::Income),
            None
        );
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
        let shown =
            reported_statement(&facts, &lines, FILING, Statement::CashFlow).expect("a statement");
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
            line(5, 3, "Rent", "Rent", false),
        ];
        let shown =
            reported_statement(&facts, &lines, FILING, Statement::CashFlow).expect("a statement");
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
                ("Rent", 0, vec![None]),
            ]
        );
    }
}
