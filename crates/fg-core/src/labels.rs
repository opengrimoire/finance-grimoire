//! The words that a company uses for its numbers.

use std::collections::HashMap;

use crate::fact::{Fact, Line, Statement};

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

/// The labels of all lines of a company, by filing and tag.
#[derive(Debug, Default)]
pub(crate) struct Labels<'a> {
    lines: HashMap<(&'a str, &'a str), Vec<&'a Line>>,
}

impl<'a> Labels<'a> {
    pub fn new(lines: &'a [Line]) -> Self {
        let mut by_tag: HashMap<_, Vec<_>> = HashMap::new();
        for line in lines {
            by_tag
                .entry((line.filing.accession.as_str(), line.tag.as_str()))
                .or_default()
                .push(line);
        }
        Self { lines: by_tag }
    }

    /// Returns the label that a fact has in its own filing. A line of the wanted statement goes first. A
    /// part of a line, for example the sales of products, has the label of the part.
    pub fn of(&self, fact: &Fact, statement: Statement) -> Option<String> {
        let accession = fact.filing.accession.as_str();
        let line = if fact.dimensions.is_empty() {
            self.lines
                .get(&(accession, fact.tag.as_str()))?
                .iter()
                .filter(|line| line.namespace == fact.namespace && !line.heading)
                // The last one of equal lines is the closing one, as for the cash of a year.
                .max_by_key(|line| line.statement == Some(statement))?
        } else {
            *self
                .lines
                .get(&(accession, member(&fact.dimensions)?))?
                .first()?
        };
        Some(clean(&line.label))
    }
}

/// Returns the name of the only member of the dimensions, without its taxonomy.
pub(crate) fn member(dimensions: &str) -> Option<&str> {
    if dimensions.contains('|') {
        return None;
    }
    let (_, name) = dimensions.split_once('=')?;
    Some(name.rsplit_once(':').map_or(name, |(_, local)| local))
}

/// Removes the unit at the end of a label. The number and the table already show it.
pub(crate) fn clean(label: &str) -> String {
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
