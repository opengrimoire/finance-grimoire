//! Turns an original filing into a safe page in which every known number has an identifier.
//!
//! The work has two passes. The first one is a small rewrite of the original bytes, because the
//! places of older numbers are byte offsets and because an HTML parser does not understand inline
//! XBRL. The second one parses the result and keeps only an allowed list of elements, attributes
//! and styles. Only the second pass makes the page safe, so an odd input can never weaken it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use ammonia::Builder;

/// Marks our identifiers between the two passes, so that the document cannot use one of them.
const OURS: &str = "finance-grimoire-place:";
/// Starts every other identifier of the document in the published page.
const THEIRS: &str = "x-";
/// Class of the box that stands for an image. The app has its style.
const IMAGE_CLASS: &str = "fg-image";
/// Elements without a place in the page, with everything inside them.
const DROPPED: [&str; 5] = ["script", "style", "title", "template", "ix:header"];
/// Elements that have no end tag in HTML.
const VOID: [&str; 6] = ["area", "br", "col", "hr", "img", "wbr"];

const ELEMENTS: [&str; 51] = [
    "a",
    "address",
    "b",
    "big",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "dir",
    "div",
    "dl",
    "dt",
    "em",
    "font",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "ins",
    "li",
    "nobr",
    "ol",
    "p",
    "pre",
    "q",
    "s",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "u",
    "ul",
];
const ATTRIBUTES: [&str; 20] = [
    "align",
    "bgcolor",
    "border",
    "cellpadding",
    "cellspacing",
    "clear",
    "color",
    "colspan",
    "dir",
    "face",
    "height",
    "id",
    "lang",
    "noshade",
    "nowrap",
    "rowspan",
    "size",
    "style",
    "valign",
    "width",
];
/// Styles that give a document its layout. Nothing here can load a file or leave its own place.
const STYLES: [&str; 54] = [
    "background",
    "background-color",
    "border",
    "border-bottom",
    "border-bottom-color",
    "border-bottom-style",
    "border-bottom-width",
    "border-collapse",
    "border-color",
    "border-left",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-right",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-spacing",
    "border-style",
    "border-top",
    "border-top-color",
    "border-top-style",
    "border-top-width",
    "border-width",
    "color",
    "direction",
    "display",
    "empty-cells",
    "float",
    "clear",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "height",
    "letter-spacing",
    "line-height",
    "list-style-type",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-width",
    "min-height",
    "min-width",
    "overflow",
    "padding",
    "text-align",
    "text-decoration",
    "text-indent",
    "text-transform",
];
const MORE_STYLES: [&str; 12] = [
    "bottom",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "position",
    "table-layout",
    "top",
    "vertical-align",
    "white-space",
    "width",
    "word-spacing",
];

/// Why a page could not be prepared.
#[derive(Debug, PartialEq, Eq)]
pub enum PageError {
    /// The file is not UTF-8.
    Encoding,
    /// An anchor of an older report does not point at the start of a cell or a table.
    WrongOffset(String),
    /// These anchors are not in the page exactly once.
    Missing(Vec<String>),
}

impl std::fmt::Display for PageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Encoding => write!(formatter, "the document is not UTF-8"),
            Self::WrongOffset(anchor) => {
                write!(
                    formatter,
                    "anchor {anchor} is not at the start of a cell or a table"
                )
            }
            Self::Missing(anchors) => {
                write!(
                    formatter,
                    "{} anchors are not in the page once",
                    anchors.len()
                )?;
                for anchor in anchors.iter().take(5) {
                    write!(formatter, " {anchor}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for PageError {}

/// Prepares the page of one original document.
///
/// An anchor is either the identifier of an inline element, or `o` and the byte offset of a cell
/// or a table in the original file. Each anchor becomes the `id` of exactly one element.
///
/// # Errors
///
/// Fails if the document is not UTF-8 or if an anchor cannot be placed exactly once.
pub fn clean_page(source: &[u8], anchors: &BTreeSet<String>) -> Result<String, PageError> {
    let text = std::str::from_utf8(source).map_err(|_| PageError::Encoding)?;
    let offsets = offsets(text, anchors)?;
    let rewrite = Rewrite {
        text,
        anchors,
        offsets,
        xhtml: is_xhtml(text),
    };
    let (body, standards) = rewrite.run();
    let (body, placed) = sanitize(&body);
    let wrong: Vec<String> = anchors
        .iter()
        .filter(|anchor| placed.get(*anchor) != Some(&1))
        .cloned()
        .collect();
    if !wrong.is_empty() {
        return Err(PageError::Missing(wrong));
    }
    // Without a document type, browsers use older layout rules. The page keeps those of the original.
    let doctype = if standards { "<!DOCTYPE html>\n" } else { "" };
    Ok(format!(
        "{doctype}<html lang=\"en\"><head><meta charset=\"utf-8\"><title>SEC filing</title></head>\
         <body>{body}</body></html>\n"
    ))
}

/// Tells whether a document has the rules of XML, in which `<div/>` is a complete element. Marked
/// numbers exist only in such documents, and some of them start without an XML declaration.
fn is_xhtml(text: &str) -> bool {
    let start = text.trim_start_matches('\u{feff}').trim_start();
    let root = text
        .match_indices('<')
        .filter_map(|(at, _)| Tag::read(&text[at..]))
        .next();
    start.starts_with("<?xml") || root.is_some_and(|root| root.attributes.contains("xmlns:ix"))
}

/// Reads the anchors of an older report. They exist only in files without inline facts.
fn offsets<'a>(
    text: &str,
    anchors: &'a BTreeSet<String>,
) -> Result<BTreeMap<usize, &'a str>, PageError> {
    let mut offsets = BTreeMap::new();
    for anchor in anchors {
        let Some(offset) = anchor
            .strip_prefix('o')
            .and_then(|digits| digits.parse().ok())
        else {
            continue;
        };
        let start = text.get(offset..).unwrap_or_default();
        let known = Tag::read(start).is_some_and(|tag| {
            !tag.closes && ["td", "th", "table"].iter().any(|name| tag.is(name))
        });
        if !known {
            return Err(PageError::WrongOffset(anchor.clone()));
        }
        offsets.insert(offset, anchor.as_str());
    }
    Ok(offsets)
}

/// A tag at the start of a text.
struct Tag<'a> {
    /// The name as written, with its prefix.
    name: &'a str,
    /// Everything between the name and the end of the tag.
    attributes: &'a str,
    closes: bool,
    self_closed: bool,
    /// Bytes of the whole tag.
    length: usize,
}

impl<'a> Tag<'a> {
    /// Reads a start or end tag. A `>` inside a quoted value does not end it.
    fn read(text: &'a str) -> Option<Self> {
        let rest = text.strip_prefix('<')?;
        let closes = rest.starts_with('/');
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        if !rest.starts_with(|first: char| first.is_ascii_alphabetic()) {
            return None;
        }
        let name_end = rest.find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')?;
        let (name, rest) = rest.split_at(name_end);
        let mut quote = None;
        let mut previous = b' ';
        for (position, byte) in rest.bytes().enumerate() {
            match quote {
                Some(open) if byte == open => quote = None,
                Some(_) => {}
                None if byte == b'>' => {
                    let inside = &rest[..position];
                    let attributes = inside.strip_suffix('/').unwrap_or(inside);
                    let length = text.len() - rest.len() + position + 1;
                    let self_closed = inside.ends_with('/') && !closes;
                    return Some(Self {
                        name,
                        attributes,
                        closes,
                        self_closed,
                        length,
                    });
                }
                // Only a quote after an equals sign opens a value.
                None if matches!(byte, b'"' | b'\'') && previous == b'=' => quote = Some(byte),
                None => {}
            }
            if !byte.is_ascii_whitespace() {
                previous = byte;
            }
        }
        None
    }

    fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// Returns the raw value of a quoted attribute.
    fn attribute(&self, wanted: &str) -> Option<&'a str> {
        let mut rest = self.attributes;
        while let Some(equals) = rest.find('=') {
            let name = rest[..equals]
                .trim_end()
                .rsplit(|c: char| c.is_ascii_whitespace())
                .next()?;
            let value = rest[equals + 1..].trim_start();
            let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
                rest = value;
                continue;
            };
            let (value, after) = value[1..].split_once(quote)?;
            if name.eq_ignore_ascii_case(wanted) {
                return Some(value);
            }
            rest = after;
        }
        None
    }
}

/// The first pass over a document.
struct Rewrite<'a> {
    text: &'a str,
    anchors: &'a BTreeSet<String>,
    offsets: BTreeMap<usize, &'a str>,
    /// The file is XML, where any element can close itself. HTML ignores that slash.
    xhtml: bool,
}

impl Rewrite<'_> {
    /// Returns the rewritten body, and whether the document names a document type.
    fn run(&self) -> (String, bool) {
        let mut out = String::with_capacity(self.text.len());
        let mut standards = false;
        let mut at = self.start();
        while let Some(found) = self.text[at..].find('<') {
            out.push_str(&self.text[at..at + found]);
            at += found;
            let rest = &self.text[at..];
            if rest.starts_with("<!--") {
                at += rest.find("-->").map_or(rest.len(), |end| end + 3);
            } else if rest.starts_with("<!") || rest.starts_with("<?") {
                standards |= rest
                    .get(..9)
                    .is_some_and(|name| name.eq_ignore_ascii_case("<!doctype"));
                at += rest.find('>').map_or(rest.len(), |end| end + 1);
            } else if let Some(tag) = Tag::read(rest) {
                at += self.write_tag(&mut out, &tag, rest, at);
            } else {
                out.push_str("&lt;");
                at += 1;
            }
        }
        out.push_str(&self.text[at..]);
        (out, standards)
    }

    /// Skips the envelope that the SEC puts around older documents.
    fn start(&self) -> usize {
        let start = self.text.trim_start();
        if !start.starts_with("<DOCUMENT>") {
            return 0;
        }
        self.text
            .find("<TEXT>")
            .map_or(0, |position| position + "<TEXT>".len())
    }

    /// Writes one tag and returns how many bytes of the original it used.
    fn write_tag(&self, out: &mut String, tag: &Tag<'_>, rest: &str, at: usize) -> usize {
        if DROPPED.iter().any(|name| tag.is(name)) {
            return if tag.closes || tag.self_closed {
                tag.length
            } else {
                skip(rest, tag)
            };
        }
        if tag
            .name
            .get(..3)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ix:"))
        {
            let ours = tag.attribute("id").filter(|id| self.anchors.contains(*id));
            match ours {
                _ if tag.closes => out.push_str("</span>"),
                Some(id) => out.push_str(&format!("<span id=\"{OURS}{id}\">")),
                None => out.push_str("<span>"),
            }
            if tag.self_closed {
                out.push_str("</span>");
            }
            return tag.length;
        }
        if tag.is("img") {
            write_image(out, tag);
            return tag.length;
        }
        let slash = if tag.closes { "/" } else { "" };
        out.push_str(&format!("<{slash}{}", tag.name));
        if let Some(anchor) = self.offsets.get(&at) {
            // It comes before the attributes of the document, and the first `id` is the valid one.
            out.push_str(&format!(" id=\"{OURS}{anchor}\""));
        }
        out.push_str(tag.attributes);
        out.push('>');
        if self.xhtml && tag.self_closed && !VOID.iter().any(|name| tag.is(name)) {
            out.push_str(&format!("</{}>", tag.name));
        }
        tag.length
    }
}

/// Returns the bytes from a start tag to the end of its element.
fn skip(rest: &str, tag: &Tag<'_>) -> usize {
    let mut at = tag.length;
    while let Some(found) = rest[at..].find("</") {
        at += found;
        if let Some(end) = Tag::read(&rest[at..])
            && end.is(tag.name)
        {
            return at + end.length;
        }
        at += 2;
    }
    rest.len()
}

/// Replaces an image with a box of the same size that has its text.
fn write_image(out: &mut String, tag: &Tag<'_>) {
    let file_name = tag.attribute("src").unwrap_or_default();
    let text = tag.attribute("alt").unwrap_or_default().trim();
    // Many documents repeat the name of the file as text, which tells a reader nothing.
    let has_text =
        !text.is_empty() && text != file_name && !text.contains(".jpg") && !text.contains(".gif");
    let label = if has_text {
        format!("Image: {text}")
    } else {
        "Image".to_owned()
    };
    let label = label.replace('<', "&lt;");
    let mut style = tag.attribute("style").unwrap_or_default().replace('"', "'");
    for name in ["width", "height"] {
        let size = tag.attribute(name).unwrap_or_default();
        if !size.is_empty() && size.bytes().all(|byte| byte.is_ascii_digit()) {
            style = format!("{name}:{size}px;{style}");
        }
    }
    out.push_str(&format!(
        "<span class=\"{IMAGE_CLASS}\" style=\"{style}\">{label}</span>"
    ));
}

/// Keeps only what a document needs to look right, and counts our identifiers in the result.
fn sanitize(body: &str) -> (String, HashMap<String, usize>) {
    let placed = Arc::new(Mutex::new(HashMap::new()));
    let counter = Arc::clone(&placed);
    let mut builder = Builder::empty();
    builder
        .tags(ELEMENTS.into())
        .clean_content_tags(HashSet::from(["script", "style", "title"]))
        .generic_attributes(ATTRIBUTES.into())
        .tag_attributes(HashMap::from([
            ("a", HashSet::from(["href", "name"])),
            ("ol", HashSet::from(["start", "type"])),
            ("ul", HashSet::from(["type"])),
        ]))
        .allowed_classes(HashMap::from([("span", HashSet::from([IMAGE_CLASS]))]))
        .link_rel(None)
        .filter_style_properties(STYLES.into_iter().chain(MORE_STYLES).collect())
        .attribute_filter(move |_, name, value| match name {
            "id" | "name" => Some(match value.strip_prefix(OURS) {
                Some(anchor) => {
                    let mut placed = counter.lock().unwrap_or_else(PoisonError::into_inner);
                    *placed.entry(anchor.to_owned()).or_insert(0) += 1;
                    Cow::Borrowed(anchor)
                }
                None => Cow::Owned(format!("{THEIRS}{value}")),
            }),
            // Links work only inside the page. The app has its own button for the page of the SEC.
            "href" => value
                .strip_prefix('#')
                .map(|target| Cow::Owned(format!("#{THEIRS}{target}"))),
            "style" => Some(Cow::Owned(safe_style(value))),
            _ => Some(Cow::Borrowed(value)),
        });
    let page = builder.clean(body).to_string();
    let placed = placed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    (page, placed)
}

/// Removes every declaration with a value that could do more than set a size, a color or a font.
fn safe_style(style: &str) -> String {
    let safe = |value: &str| {
        let plain = |c: char| c.is_alphanumeric() || " \t\r\n#%.,-+/'\"!()".contains(c);
        let calls = value.match_indices('(').all(|(at, _)| {
            let before = value[..at].to_ascii_lowercase();
            before.ends_with("rgb") || before.ends_with("rgba")
        });
        value.chars().all(plain) && calls
    };
    style
        .split(';')
        .filter(|part| {
            part.split_once(':').is_some_and(|(name, value)| {
                // Superscripts and page footers use these two. The others keep something in view while the page scrolls.
                let name = name.trim();
                // An escaped letter could hide the name of a property.
                let known = name.bytes().all(|c| c.is_ascii_alphabetic() || c == b'-');
                let moves = name.eq_ignore_ascii_case("position");
                let value = value.trim();
                known && safe(value) && (!moves || ["relative", "absolute"].contains(&value))
            })
        })
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchors(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    /// Returns the inside of the body of a clean page.
    fn body(source: &str, names: &[&str]) -> String {
        let page = clean_page(source.as_bytes(), &anchors(names)).expect("a clean page");
        let start = page.find("<body>").expect("a body") + "<body>".len();
        page[start..page.rfind("</body>").expect("an end")].to_owned()
    }

    #[test]
    fn nothing_active_or_remote_remains() {
        let hostile = r##"<html><head><title>t</title><style>td{background:url(https://evil.test/a)}</style>
            <link rel="stylesheet" href="https://evil.test/b"><meta http-equiv="refresh" content="0;url=https://evil.test">
            <base href="https://evil.test/"></head><body onload="steal()" background="https://evil.test/c">
            <script>steal("</div>")</script><SCRIPT src="https://evil.test/d"></SCRIPT>
            <img src="https://evil.test/e" onerror="steal()" alt="A chart">
            <iframe src="https://evil.test/f"></iframe><object data="https://evil.test/g"></object><embed src="https://evil.test/h">
            <form action="https://evil.test/i"><input name="x"><button formaction="javascript:steal()">Go</button></form>
            <a href="javascript:steal()">One</a><a href=" java&#x73;cript:steal()">Two</a><a href="https://evil.test/j">Three</a>
            <svg onload="steal()"><a xlink:href="javascript:steal()"><animate attributeName="href" values="javascript:steal()"/></a></svg>
            <math><mtext><table><mglyph><style><img src=x onerror=steal()></style></mglyph></table></mtext></math>
            <table background="https://evil.test/k"><tr><td style="color:red;background:url(https://evil.test/l)">Four</td>
            <td style="background-image:url('//evil.test/m');width:10%">Five</td>
            <td style="width:e\78pression(steal());background:\75rl(//evil.test/n);height:5pt">Six</td>
            <td style="position:fixed;top:0;behavior:url(#x);-moz-binding:url(//evil.test/o)" onclick="steal()">Seven</td>
            <td style="p\6fsition:\66ixed;p\6fsition:sticky;height:6pt">Eight</td></tr></table>
            <noscript><p title="</noscript><img src=x onerror=steal()>"></noscript><audio src="https://evil.test/p"></audio>
            </body></html>"##;
        let clean = body(hostile, &[]);
        for word in [
            "evil", "steal", "script", "url(", "src=", "href", "<img", "<svg", "<iframe",
            "<object", "<embed", "<form", "<input", "<button", "<style", "<link", "<meta", "<base",
            "fixed", "behavior", "binding",
        ] {
            // The text of a `noscript` element is shown as text, so its tags are escaped.
            assert!(
                !clean
                    .replace("&lt;img src=x onerror=steal()&gt;", "")
                    .contains(word),
                "{word} in {clean}"
            );
        }
        for word in [
            "Image: A chart",
            "One",
            "Two",
            "Three",
            "Four",
            "Five",
            "Six",
            "Seven",
            "color:red",
            "width:10%",
        ] {
            assert!(clean.contains(word), "{word} not in {clean}");
        }
    }

    #[test]
    fn inline_numbers_become_plain_elements_with_their_identifier() {
        let source = r#"<?xml version="1.0"?><html xmlns:ix="x"><body><div style="display:none"><ix:header><ix:hidden>
            <ix:nonNumeric id="f-1" name="a">secret</ix:nonNumeric></ix:hidden></ix:header></div>
            <table><tr><td/><td><ix:nonFraction id="f-2" name="b" format="a>b">1,234</ix:nonFraction></td>
            <td><ix:nonFraction name="c" id='f-3'/></td></tr></table>
            <ix:continuation id="f-4"><p id="f-2">text</p></ix:continuation></body></html>"#;
        let clean = body(source, &["f-2", "f-3"]);
        assert!(
            clean.contains(r#"<td></td><td><span id="f-2">1,234</span></td>"#),
            "{clean}"
        );
        assert!(
            clean.contains(r#"<td><span id="f-3"></span></td>"#),
            "{clean}"
        );
        assert!(
            clean.contains(r#"<span><p id="x-f-2">text</p></span>"#),
            "{clean}"
        );
        assert!(!clean.contains("secret"), "{clean}");
    }

    #[test]
    fn a_hidden_or_repeated_anchor_is_an_error() {
        let source = r#"<ix:header><ix:nonFraction id="f-1">1</ix:nonFraction></ix:header>
            <ix:nonFraction id="f-2">1</ix:nonFraction><ix:nonFraction id="f-2">1</ix:nonFraction>
            <ix:nonFraction id="f-3">1</ix:nonFraction>"#;
        let error = clean_page(source.as_bytes(), &anchors(&["f-1", "f-2", "f-3"]));
        assert_eq!(
            error,
            Err(PageError::Missing(vec!["f-1".to_owned(), "f-2".to_owned()]))
        );
    }

    #[test]
    fn a_cell_of_an_older_report_gets_its_offset() {
        let source = "<DOCUMENT>\n<TYPE>10-K\n<TEXT>\n<html><p>\u{2019}</p><table><tr>\
            <td id=\"o1\" style=\"width:9%\">229,234</td></tr></table></html>";
        let cell = source.find("<td").expect("a cell");
        let table = source.find("<table").expect("a table");
        let clean = body(source, &[&format!("o{cell}"), &format!("o{table}")]);
        assert!(
            clean.contains(&format!("<table id=\"o{table}\">")),
            "{clean}"
        );
        assert!(
            clean.contains(&format!(
                "<td id=\"o{cell}\" style=\"width:9%\">229,234</td>"
            )),
            "{clean}"
        );
        assert!(!clean.contains("10-K"), "{clean}");
        // The next byte is inside the tag, and the third byte of the quote is inside a character.
        for wrong in [
            cell + 1,
            source.find('\u{2019}').expect("a quote") + 1,
            source.len() + 9,
        ] {
            let anchor = format!("o{wrong}");
            let error = clean_page(source.as_bytes(), &anchors(&[&anchor]));
            assert_eq!(error, Err(PageError::WrongOffset(anchor)));
        }
    }

    #[test]
    fn links_inside_the_document_still_work() {
        let clean = body(
            r##"<a href="#part1">Part 1</a><a name="part1"></a><div id="part2"></div>"##,
            &[],
        );
        assert_eq!(
            clean,
            r##"<a href="#x-part1">Part 1</a><a name="x-part1"></a><div id="x-part2"></div>"##
        );
    }

    #[test]
    fn a_superscript_keeps_its_place() {
        let clean = body(
            r#"<span style="font-size:5pt;position:relative;top:-3pt">1</span>"#,
            &[],
        );
        assert_eq!(
            clean,
            r#"<span style="font-size:5pt;position:relative;top:-3pt">1</span>"#
        );
    }

    #[test]
    fn the_layout_rules_of_the_original_stay() {
        let page = |source: &str| clean_page(source.as_bytes(), &BTreeSet::new()).expect("a page");
        assert!(
            page("<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\"><html></html>")
                .starts_with("<!DOCTYPE html>")
        );
        assert!(page("<?xml version='1.0'?><html></html>").starts_with("<html"));
        assert_eq!(
            clean_page(b"\xff", &BTreeSet::new()),
            Err(PageError::Encoding)
        );
    }

    #[test]
    fn an_image_leaves_a_box_of_its_size() {
        let clean = body(
            r#"<img src="g1.jpg" width="80" height="4;x" style="float:left"><p style="font:8pt/10pt serif">1</p>"#,
            &[],
        );
        assert!(clean.contains("width:80px;float:left\">Image<"), "{clean}");
        assert!(clean.contains("font:8pt / 10pt serif"), "{clean}");
    }

    #[test]
    fn marked_documents_follow_the_rules_of_xml() {
        let root = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:ix="http://www.xbrl.org/2013/inlineXBRL"><body>"#;
        for start in ["", "<?xml version=\"1.0\"?>\n", "\u{feff}<!-- a > b -->\n"] {
            let clean = body(&format!("{start}{root}<div/><p>1</p></body></html>"), &[]);
            assert!(clean.ends_with("<div></div><p>1</p>"), "{clean}");
        }
    }
}
