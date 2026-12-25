//! Finds the sections of a filing in its table of contents.
//!
//! The words and the order are those of the company. A filing without a table of contents, or with one that
//! has no links, has no known sections.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::tags::{Tags, attributes, plain};

/// Fewer entries are only links in the text.
const FEWEST: usize = 3;
/// Longest text of an entry, in letters. A longer one is a paragraph with a link.
const LONGEST: usize = 200;
/// Longest number of a page, in letters.
const LONGEST_PAGE: usize = 3;
/// Elements that start a new line. Outside a table, each entry has its own.
const LINES: [&str; 11] = [
    "div", "p", "li", "dt", "dd", "h1", "h2", "h3", "h4", "h5", "h6",
];
/// Words before a number that belongs to them, and is not the number of a page.
const COUNTED: [&str; 5] = ["item", "items", "part", "note", "exhibit"];

/// A section of a document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// Name in the table of contents, in the words of the company.
    pub label: String,
    /// Name of the place in the page where the section starts.
    pub place: String,
}

/// A line of the page that has links to other places of it.
#[derive(Debug)]
struct Entry {
    position: usize,
    label: String,
    /// The places, each with the words of its links.
    targets: Vec<(String, String)>,
}

/// The line that is being read.
#[derive(Debug, Default)]
struct Line {
    cells: Vec<String>,
    targets: Vec<(String, String)>,
    /// Letters inside a link.
    linked: usize,
    is_row: bool,
}

/// Finds the sections of a clean page, in the order of its table of contents.
#[must_use]
pub fn sections(page: &str) -> Vec<Section> {
    let (entries, places) = read(page);
    let mut found: Vec<Section> = Vec::new();
    let mut known = HashSet::new();
    // The table of contents is before all that it lists. So it ends where its first section starts.
    let mut first = usize::MAX;
    for entry in entries {
        if entry.position > first {
            if found.len() >= FEWEST {
                break;
            }
            found.clear();
            known.clear();
            first = usize::MAX;
        }
        let ahead: Vec<_> = entry
            .targets
            .into_iter()
            .filter_map(|(place, words)| Some((*places.get(&place)?, place, words)))
            .filter(|(position, ..)| *position > entry.position)
            .collect();
        let is_alone = ahead.len() == 1;
        for (position, place, words) in ahead {
            first = first.min(position);
            let label = if is_alone {
                entry.label.clone()
            } else {
                without_page(&words)
            };
            if !label.chars().any(char::is_alphabetic) {
                continue;
            }
            if known.insert(place.clone()) {
                found.push(Section { label, place });
            } else if let Some(last) = found.last_mut()
                && last.place == place
                && is_only_number(&last.label)
                && !is_only_number(&label)
            {
                // The number of an item can be in one line and its name in the next one.
                last.label = format!("{} {label}", last.label);
            }
        }
    }
    if found.len() < FEWEST {
        found.clear();
    }
    found
}

/// Tells whether a label has a number but no name, such as "Item 3.".
fn is_only_number(label: &str) -> bool {
    let mut words = label.split_whitespace();
    words
        .next()
        .is_some_and(|word| COUNTED.contains(&word.to_lowercase().as_str()))
        && words.count() == 1
}

/// Reads the lines with links, and the position of every name.
fn read(page: &str) -> (Vec<Entry>, HashMap<String, usize>) {
    let mut entries = Vec::new();
    let mut places = HashMap::new();
    let mut lines = vec![Line::default()];
    let mut target: Option<String> = None;
    let mut end = 0;
    for tag in Tags::new(page, 0..page.len()) {
        let words = &page[end..tag.range.start];
        if let Some(line) = lines.last_mut() {
            line.push(words, target.as_deref());
        }
        end = tag.range.end;
        if !tag.is_end {
            for (name, value) in attributes(&tag) {
                if name == "id" || (name == "name" && tag.name == "a") {
                    places.entry(plain(&page[value])).or_insert(tag.range.start);
                } else if name == "href" && tag.name == "a" {
                    target = page[value].strip_prefix('#').map(plain);
                }
            }
        }
        let is_in_row = lines.last().is_some_and(|line| line.is_row);
        match (tag.name, tag.is_end) {
            ("a", true) => target = None,
            ("tr", false) => lines.push(Line {
                is_row: true,
                ..Line::default()
            }),
            ("tr", true) if lines.len() > 1 => {
                entries.extend(lines.pop().and_then(|line| line.entry(tag.range.start)));
            }
            ("td" | "th", false) => {
                if let Some(line) = lines.last_mut() {
                    line.cells.push(String::new());
                }
            }
            ("br", _) => {
                if let Some(line) = lines.last_mut() {
                    line.push(" ", None);
                }
            }
            (name, _) if LINES.contains(&name) => {
                if let Some(line) = lines.last_mut() {
                    if is_in_row {
                        line.push(" ", None);
                    } else {
                        entries.extend(std::mem::take(line).entry(tag.range.start));
                    }
                }
            }
            _ => {}
        }
    }
    (entries, places)
}

impl Line {
    fn push(&mut self, words: &str, target: Option<&str>) {
        if words.is_empty() {
            return;
        }
        if self.cells.is_empty() {
            self.cells.push(String::new());
        }
        let words = plain(words);
        if let Some(cell) = self.cells.last_mut() {
            cell.push_str(&words);
        }
        let Some(target) = target else { return };
        self.linked += letters(&words);
        match self.targets.iter_mut().find(|(place, _)| place == target) {
            Some((_, text)) => text.push_str(&words),
            None => self.targets.push((target.to_owned(), words)),
        }
    }

    /// Returns the line if it is one of a table of contents.
    fn entry(self, position: usize) -> Option<Entry> {
        if self.targets.is_empty() {
            return None;
        }
        // In a row, the link can be only on the number of the page. In a line of text, most of it is a link.
        let total: usize = self.cells.iter().map(|cell| letters(cell)).sum();
        if total > LONGEST || (!self.is_row && self.linked * 2 < total) {
            return None;
        }
        let mut cells: Vec<&str> = self.cells.iter().map(|cell| cell.trim()).collect();
        let count = cells.len();
        while cells.len() > 1 && cells.last().is_some_and(|cell| is_page(cell)) {
            cells.pop();
        }
        let text = cells.join(" ");
        Some(Entry {
            position,
            label: if cells.len() < count {
                in_one_line(&text)
            } else {
                without_page(&text)
            },
            targets: self.targets,
        })
    }
}

fn letters(text: &str) -> usize {
    text.chars().filter(|letter| letter.is_alphabetic()).count()
}

/// Tells whether a text is the number of a page, such as `12`, `F-3` or `iv`, the title of these numbers, or
/// has no words at all.
fn is_page(text: &str) -> bool {
    let core = text.trim_matches(|letter: char| !letter.is_alphanumeric());
    let core = core.strip_prefix("F-").unwrap_or(core);
    core.eq_ignore_ascii_case("page")
        || core.chars().all(|letter| !letter.is_alphabetic())
        || (core.len() < 6 && core.chars().all(|letter| "ivx".contains(letter)))
}

/// Puts one space between words.
fn in_one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

/// Removes the number of the page at the end of a text, and the dots before it. A year stays.
fn without_page(text: &str) -> String {
    let line = in_one_line(text);
    let Some((before, last)) = line.rsplit_once(' ') else {
        return line;
    };
    let word = before.rsplit(' ').next().unwrap_or_default().to_lowercase();
    if last.len() > LONGEST_PAGE || !is_page(last) || COUNTED.contains(&word.as_str()) {
        return line;
    }
    before.trim_end_matches(['.', ' ']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(page: &str) -> Vec<(String, String)> {
        let one = |section: Section| (section.label, section.place);
        sections(page).into_iter().map(one).collect()
    }

    fn expected(sections: &[(&str, &str)]) -> Vec<(String, String)> {
        let one = |(label, place): &(&str, &str)| ((*label).to_owned(), (*place).to_owned());
        sections.iter().map(one).collect()
    }

    const PLACES: &str =
        "<div id=\"x-a\">A</div><p id=\"x-b\">B</p><a name=\"x-c\">C</a><p id=\"x-d\"></p>";

    #[test]
    fn rows_have_the_words_of_the_company() {
        let row = |cells: &[&str], place: &str| {
            let cells = cells
                .iter()
                .map(|cell| format!("<td><div><a href=\"#{place}\">{cell}</a></div></td>"));
            format!("<tr>{}</tr>", cells.collect::<String>())
        };
        let page = format!(
            "<table>{}{}{}</table>{PLACES}",
            row(&["PART I", "Page"], "x-a"),
            row(&["Item 1.", "Research &amp;  development", "4"], "x-b"),
            row(&["", "Balance sheets as of June 30, 2026", "F-3"], "x-c"),
        );
        let wanted = [
            ("PART I", "x-a"),
            ("Item 1. Research & development", "x-b"),
            ("Balance sheets as of June 30, 2026", "x-c"),
        ];
        assert_eq!(found(&page), expected(&wanted));
    }

    #[test]
    fn the_link_can_be_only_on_the_page_number() {
        let page = format!(
            "<table><tr><td>Business</td><td><a href=\"#x-a\">4</a></td></tr>\
             <tr><td>Risks</td><td><a href=\"#x-b\">9</a></td></tr>\
             <tr><td>Item 2</td><td><a href=\"#x-c\">12</a></td></tr></table>{PLACES}"
        );
        let wanted = [("Business", "x-a"), ("Risks", "x-b"), ("Item 2", "x-c")];
        assert_eq!(found(&page), expected(&wanted));
    }

    #[test]
    fn a_name_can_be_in_the_line_after_its_number() {
        let page = format!(
            "<table><tr><td><a href=\"#x-a\">Item 3.</a></td></tr>\
             <tr><td><a href=\"#x-a\">Market risk</a></td><td>9</td></tr>\
             <tr><td><a href=\"#x-a\">Interest</a></td></tr>\
             <tr><td><a href=\"#x-b\">Item 4.</a></td></tr>\
             <tr><td><a href=\"#x-c\">Controls</a></td></tr></table>{PLACES}"
        );
        let wanted = [
            ("Item 3. Market risk", "x-a"),
            ("Item 4.", "x-b"),
            ("Controls", "x-c"),
        ];
        assert_eq!(found(&page), expected(&wanted));
    }

    #[test]
    fn lines_without_a_table_also_work() {
        let page = format!(
            "<p><a href=\"#x-a\">Business .... 4</a></p><p><a href=\"#x-b\">Item 7</a></p>\
             <p><a href=\"#x-c\">Balance sheets as of June 30, 2026</a></p>{PLACES}"
        );
        let wanted = [
            ("Business", "x-a"),
            ("Item 7", "x-b"),
            ("Balance sheets as of June 30, 2026", "x-c"),
        ];
        assert_eq!(found(&page), expected(&wanted));
    }

    #[test]
    fn links_in_the_text_are_not_sections() {
        let link = |place: &str| {
            format!("<p>As the note on taxes explains, see <a href=\"#{place}\">Note</a>.</p>")
        };
        let page = format!("{}{}{}{PLACES}", link("x-a"), link("x-b"), link("x-c"));
        assert!(found(&page).is_empty());
        let few = format!("<p><a href=\"#x-a\">One</a></p><p><a href=\"#x-b\">Two</a></p>{PLACES}");
        assert!(found(&few).is_empty());
    }

    #[test]
    fn the_table_of_contents_ends_where_its_first_section_starts() {
        let entry = |place: &str| format!("<p><a href=\"#{place}\">{place}</a></p>");
        let (a, b, c, d) = (entry("x-a"), entry("x-b"), entry("x-c"), entry("x-d"));
        // A link to the table of contents itself comes before it.
        let page = format!(
            "<p><a href=\"#x-t\">Contents</a></p><div id=\"x-t\"></div>{a}{b}{c}{PLACES}{d}"
        );
        let places = |page: &str| -> Vec<String> {
            found(page).into_iter().map(|(_, place)| place).collect()
        };
        assert_eq!(places(&page), ["x-a", "x-b", "x-c"]);
    }
}
