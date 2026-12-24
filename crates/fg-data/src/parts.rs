//! Cuts the page of a filing into parts.
//!
//! A filing can have 9 MB, and an engine needs seconds to lay it out. The window does not answer during that
//! time. So the app shows one part of the page at a time, with links to the parts before and after it.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;

use crate::user::Language;

/// Size from which a part can end, in bytes.
const SMALLEST: usize = 60 * 1024;
/// Size at which a part ends if there is a place to cut. A longer table stays in one piece.
const LARGEST: usize = 120 * 1024;

const HEAD_END: &str = "</head>";
const BODY: &str = "<body>";
const BODY_END: &str = "</body>";
/// Name of the end of a part, where the link to the part before goes. A name of the document starts with `x-`.
const END: &str = "finance-grimoire-end";

/// Elements that have no end tag.
const VOID: [&str; 6] = ["area", "br", "col", "hr", "img", "wbr"];
/// Elements that start a new line, so that a cut before them does not break one.
const BLOCKS: [&str; 18] = [
    "address",
    "blockquote",
    "center",
    "div",
    "dl",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "ol",
    "p",
    "pre",
    "table",
    "ul",
    "dir",
];
/// Elements that can end in one part and start again in the next one. A table or a list cannot.
const WRAPPERS: [&str; 10] = [
    "b", "center", "div", "em", "font", "i", "ins", "span", "strong", "u",
];

/// The page of a document, cut into parts.
#[derive(Debug)]
pub struct Parts {
    page: String,
    parts: Vec<Part>,
    /// The part of each place that a link can go to.
    places: HashMap<String, usize>,
}

#[derive(Debug)]
struct Part {
    content: Range<usize>,
    /// Start tags of the elements around the first byte, from the outside in.
    open: Vec<Range<usize>>,
}

/// A place where the page can be cut.
#[derive(Debug)]
struct Cut {
    position: usize,
    /// The document has a line here. Most filings have one at the end of each printed page, so a title stays
    /// with its table.
    after_line: bool,
    open: Vec<Range<usize>>,
}

/// A tag of a clean page.
#[derive(Debug)]
struct Tag<'a> {
    name: &'a str,
    is_end: bool,
    range: Range<usize>,
    text: &'a str,
}

impl Parts {
    /// Cuts a clean page, as the pipeline wrote it.
    #[must_use]
    pub fn new(page: String) -> Self {
        let start = page.find(BODY).map_or(0, |at| at + BODY.len());
        let end = page.rfind(BODY_END).unwrap_or(page.len()).max(start);
        let (cuts, found) = read(&page, start..end);
        let parts = divide(cuts, start..end);
        let mut places = HashMap::with_capacity(found.len());
        for (name, position) in found {
            let part = parts.partition_point(|part| part.content.end <= position);
            // The first of two equal names is the one that a link goes to.
            places.entry(name).or_insert(part);
        }
        Self {
            page,
            parts,
            places,
        }
    }

    /// Returns the number of parts. There is always one.
    #[must_use]
    pub fn count(&self) -> usize {
        self.parts.len()
    }

    /// Returns the part that has a place, counted from 0.
    #[must_use]
    pub fn part_of(&self, place: &str) -> Option<usize> {
        self.places.get(place).copied()
    }

    /// Returns a part as it is in the clean page. The parts together are the whole body.
    #[must_use]
    pub fn content(&self, number: usize) -> Option<&str> {
        let part = self.parts.get(number)?;
        Some(&self.page[part.content.clone()])
    }

    /// Writes a part as a complete page, or nothing if there is no such part.
    #[must_use]
    pub fn render(&self, number: usize, language: Language, style: &str) -> Option<String> {
        let part = self.parts.get(number)?;
        let head = self.page.find(HEAD_END)?;
        let start = self.parts.first()?.content.start;
        let end = self.parts.last()?.content.end;
        let mut out =
            String::with_capacity(part.content.len() + part.content.len() / 8 + style.len());
        out.push_str(&self.page[..head]);
        out.push_str("<style>");
        out.push_str(style);
        out.push_str("</style>");
        out.push_str(&self.page[head..start]);
        self.links(&mut out, number, language, None);
        for tag in &part.open {
            push_without_name(&mut out, &self.page[tag.clone()]);
        }
        self.push_content(&mut out, number, language);
        for tag in self
            .parts
            .get(number + 1)
            .iter()
            .flat_map(|next| next.open.iter().rev())
        {
            let _ = write!(out, "</{}>", name_of(&self.page[tag.start + 1..tag.end]));
        }
        self.links(&mut out, number, language, Some(END));
        out.push_str(&self.page[end..]);
        Some(out)
    }

    /// Copies a part. A link to a place in another part gets the number of that part.
    fn push_content(&self, out: &mut String, number: usize, language: Language) {
        let Range { mut start, end } = self.parts[number].content;
        for tag in Tags::new(&self.page, start..end) {
            if tag.name != "a" || tag.is_end {
                continue;
            }
            let Some((_, value)) = attributes(&tag).find(|(name, _)| *name == "href") else {
                continue;
            };
            let target = self.page[value.clone()].strip_prefix('#').map(plain);
            let part = target.and_then(|target| self.part_of(&target));
            if let Some(part) = part.filter(|part| *part != number) {
                out.push_str(&self.page[start..value.start]);
                out.push_str(&address(part, language));
                start = value.start;
            }
        }
        out.push_str(&self.page[start..end]);
    }

    /// Writes the links to the parts before and after this one.
    fn links(&self, out: &mut String, number: usize, language: Language, id: Option<&str>) {
        if self.count() < 2 {
            return;
        }
        let (code, before, after) = match language {
            Language::En => ("en", "Previous part", "Next part"),
            Language::Es => ("es", "Parte anterior", "Parte siguiente"),
        };
        let (current, count) = (number + 1, self.count());
        let place = match language {
            Language::En => format!("Part {current} of {count}"),
            Language::Es => format!("Parte {current} de {count}"),
        };
        let _ = write!(out, "<nav class=\"fg-parts\" lang=\"{code}\"");
        if let Some(id) = id {
            let _ = write!(out, " id=\"{id}\"");
        }
        out.push('>');
        if let Some(part) = number.checked_sub(1) {
            let address = address(part, language);
            let _ = write!(out, "<a href=\"{address}#{END}\">{before}</a>");
        }
        let _ = write!(out, "<span>{place}</span>");
        if current < count {
            let address = address(current, language);
            let _ = write!(out, "<a href=\"{address}\">{after}</a>");
        }
        out.push_str("</nav>");
    }
}

/// Returns the address of a part from another part of the same document, ready for an attribute.
fn address(part: usize, language: Language) -> String {
    let language = match language {
        Language::En => "en",
        Language::Es => "es",
    };
    format!("?part={}&amp;language={language}", part + 1)
}

/// Finds the places where the page can be cut, and the position of every name.
fn read(page: &str, body: Range<usize>) -> (Vec<Cut>, Vec<(String, usize)>) {
    let mut cuts = Vec::new();
    let mut places = Vec::new();
    // The elements around the current position, and how many of them cannot be divided.
    let mut open: Vec<(&str, Range<usize>)> = Vec::new();
    let mut whole = 0_usize;
    let wrappers =
        |open: &[(&str, Range<usize>)]| open.iter().map(|(_, tag)| tag.clone()).collect();
    for tag in Tags::new(page, body) {
        if tag.is_end {
            // A clean page closes every element in order.
            if let Some((name, _)) = open.pop()
                && !WRAPPERS.contains(&name)
            {
                whole -= 1;
            }
            continue;
        }
        if whole == 0 && BLOCKS.contains(&tag.name) {
            cuts.push(Cut {
                position: tag.range.start,
                after_line: false,
                open: wrappers(&open),
            });
        }
        for (name, value) in attributes(&tag) {
            if name == "id" || (name == "name" && tag.name == "a") {
                places.push((plain(&page[value]), tag.range.start));
            }
        }
        if whole == 0 && tag.name == "hr" {
            cuts.push(Cut {
                position: tag.range.end,
                after_line: true,
                open: wrappers(&open),
            });
        }
        if !VOID.contains(&tag.name) {
            whole += usize::from(!WRAPPERS.contains(&tag.name));
            open.push((tag.name, tag.range));
        }
    }
    (cuts, places)
}

/// Chooses the cuts. The parts together are the whole body.
fn divide(mut cuts: Vec<Cut>, body: Range<usize>) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut start = body.start;
    let mut open = Vec::new();
    while body.end - start > LARGEST {
        let from = cuts.partition_point(|cut| cut.position < start + SMALLEST);
        let to = cuts.partition_point(|cut| cut.position <= start + LARGEST);
        let best = (from..to)
            .max_by_key(|&at| (cuts[at].after_line, Reverse(cuts[at].open.len()), at))
            .or_else(|| (to < cuts.len()).then_some(to));
        let Some(best) = best else { break };
        let cut = &mut cuts[best];
        parts.push(Part {
            content: start..cut.position,
            open: std::mem::replace(&mut open, std::mem::take(&mut cut.open)),
        });
        start = cut.position;
    }
    parts.push(Part {
        content: start..body.end,
        open,
    });
    parts
}

/// Writes a start tag again without its names. A name belongs to the first part only.
fn push_without_name(out: &mut String, tag: &str) {
    let whole = Tag {
        name: name_of(&tag[1..]),
        is_end: false,
        range: 0..tag.len(),
        text: tag,
    };
    let _ = write!(out, "<{}", whole.name);
    for (name, value) in attributes(&whole) {
        if name != "id" && name != "name" {
            let _ = write!(out, " {name}=\"{}\"", &tag[value]);
        }
    }
    out.push('>');
}

/// Goes through the tags of a clean page. Its text and its values have no `<`, its values have no quotes, and
/// it has no comments.
struct Tags<'a> {
    page: &'a str,
    rest: Range<usize>,
}

impl<'a> Tags<'a> {
    const fn new(page: &'a str, rest: Range<usize>) -> Self {
        Self { page, rest }
    }
}

impl<'a> Iterator for Tags<'a> {
    type Item = Tag<'a>;

    fn next(&mut self) -> Option<Tag<'a>> {
        let start = self.rest.start + self.page[self.rest.clone()].find('<')?;
        let mut is_quoted = false;
        let length = self.page.as_bytes()[start..self.rest.end]
            .iter()
            .position(|&byte| {
                is_quoted ^= byte == b'"';
                byte == b'>' && !is_quoted
            })?;
        let end = start + length + 1;
        self.rest.start = end;
        let is_end = self.page.as_bytes()[start + 1] == b'/';
        Some(Tag {
            name: name_of(&self.page[start + 1 + usize::from(is_end)..end]),
            is_end,
            range: start..end,
            text: &self.page[start..end],
        })
    }
}

fn name_of(tag: &str) -> &str {
    let end = tag.find(|letter: char| !letter.is_ascii_alphanumeric());
    &tag[..end.unwrap_or(tag.len())]
}

/// Lists the attributes of a tag. Each value is a range of the page.
fn attributes<'a>(tag: &Tag<'a>) -> impl Iterator<Item = (&'a str, Range<usize>)> + use<'a> {
    let (text, offset) = (tag.text, tag.range.start);
    let mut at = 1 + tag.name.len();
    std::iter::from_fn(move || {
        let name = at + text[at..].find("=\"")?;
        let start = name + 2;
        let end = start + text[start..].find('"')?;
        let found = (text[at..name].trim(), offset + start..offset + end);
        at = end + 1;
        Some(found)
    })
}

/// Reads the value of an attribute as the engine does.
fn plain(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body>";
    const LAST: &str = "</body></html>\n";

    fn text(bytes: usize) -> String {
        "a ".repeat(bytes / 2)
    }

    fn cut(body: &str) -> Parts {
        Parts::new(format!("{HEAD}{body}{LAST}"))
    }

    fn render(parts: &Parts, number: usize) -> String {
        parts.render(number, Language::En, "p{}").expect("a part")
    }

    #[test]
    fn a_small_page_stays_whole() {
        let parts = cut("<p id=\"n1\">1</p>");
        assert_eq!(parts.count(), 1);
        assert_eq!(parts.part_of("n1"), Some(0));
        let page = HEAD.replace("</head>", "<style>p{}</style></head>");
        assert_eq!(render(&parts, 0), format!("{page}<p id=\"n1\">1</p>{LAST}"));
        assert!(parts.render(1, Language::En, "").is_none());
    }

    #[test]
    fn a_part_ends_after_a_line_of_the_document() {
        let block = format!("<p>{}</p>", text(20 * 1024));
        let parts = cut(&format!("{}<hr>{}", block.repeat(4), block.repeat(5)));
        assert_eq!(parts.count(), 2);
        assert!(render(&parts, 0).contains("</p><hr><nav"));
    }

    #[test]
    fn what_is_around_a_cut_closes_and_opens_again() {
        let block = format!("<p>{}</p>", text(150 * 1024));
        let parts = cut(&format!(
            "<div style=\"a>b\" id=\"x-all\"><span>{block}{block}</span></div>"
        ));
        assert_eq!(parts.count(), 2);
        assert!(render(&parts, 0).contains("</p></span></div><nav"));
        assert!(render(&parts, 1).contains("</nav><div style=\"a>b\"><span><p>"));
        assert_eq!(parts.part_of("x-all"), Some(0));
    }

    #[test]
    fn a_table_is_never_cut() {
        let row = format!("<tr><td><p>{}</p></td></tr>", text(100 * 1024));
        let parts = cut(&format!(
            "<p>1</p><table><tbody>{}</tbody></table><p>2</p>",
            row.repeat(5)
        ));
        assert_eq!(parts.count(), 2);
        assert!(render(&parts, 0).contains("</table><nav"));
    }

    #[test]
    fn links_go_to_other_parts() {
        let block = format!("<p>{}</p>", text(150 * 1024));
        let body = format!(
            "<a href=\"#x-1\">1</a><a href=\"#x-2\">2</a><a href=\"#x-3\">3</a>\
             <a name=\"x-1\"></a>{block}<p id=\"x-2\">{}</p>{block}",
            text(150 * 1024)
        );
        let parts = cut(&body);
        assert_eq!(parts.count(), 3);
        let first = render(&parts, 0);
        assert!(first.contains("<a href=\"#x-1\">1</a>"));
        assert!(first.contains("<a href=\"?part=2&amp;language=en#x-2\">2</a>"));
        assert!(first.contains("<a href=\"#x-3\">3</a>"));
        assert!(!first.contains("Previous part"));
        let middle = parts.render(1, Language::Es, "").expect("a part");
        assert!(middle.contains(
            "<a href=\"?part=1&amp;language=es#finance-grimoire-end\">Parte anterior</a>"
        ));
        assert!(middle.contains("<span>Parte 2 de 3</span>"));
        assert!(middle.contains("<a href=\"?part=3&amp;language=es\">Parte siguiente</a>"));
        assert!(!render(&parts, 2).contains("Next part"));
    }

    #[test]
    fn a_strange_page_does_not_stop_the_app() {
        for page in [
            "",
            "<",
            "</p>",
            "<body>",
            "</body><body>",
            "<p",
            "<p a=\"",
            "</head>",
            "<é>",
        ] {
            let parts = Parts::new(page.to_owned());
            assert_eq!(parts.count(), 1);
            let _ = parts.render(0, Language::En, "");
        }
    }
}
