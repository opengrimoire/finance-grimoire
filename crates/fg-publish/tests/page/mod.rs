//! Reads a number from a page of a filing as a person does, without the data files.

use rust_decimal::Decimal;

/// A number as the page shows it.
#[derive(Debug, PartialEq, Eq)]
pub struct Printed {
    /// Words of the marked element.
    pub text: String,
    /// The digits without a sign or a scale. Nothing if the words are not a number.
    pub digits: Option<Decimal>,
    /// The number is in parentheses or has a minus sign.
    pub is_negative: bool,
}

/// Reads the element that has the identifier. Returns nothing if the page has no such element.
pub fn printed(page: &str, anchor: &str) -> Option<Printed> {
    let mark = page.find(&format!(" id=\"{anchor}\""))?;
    let start = page[..mark].rfind('<')?;
    let name: String = page[start + 1..]
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    let content = start + page[start..].find('>')? + 1;
    let text = words(element(&page[content..], &name)?);
    let before = words(&page[page[..start].rfind("<t").unwrap_or(0)..start]);
    let before = before.trim_end_matches(['$', ' ']);
    let is_negative = [before, text.trim_start_matches(['$', ' '])]
        .iter()
        .zip([true, false])
        .any(|(part, at_end)| {
            let signs = ['(', '-', '\u{2212}'];
            if at_end {
                part.ends_with(signs)
            } else {
                part.starts_with(signs)
            }
        });
    Some(Printed {
        digits: number(&text),
        is_negative,
        text,
    })
}

/// Returns the content of an element, up to its own end tag.
fn element<'a>(content: &'a str, name: &str) -> Option<&'a str> {
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    let mut depth = 1;
    let mut place = 0;
    loop {
        let end = place + content[place..].find(&close)?;
        depth += content[place..end]
            .match_indices(&open)
            .filter(|(at, _)| content[place + at + open.len()..].starts_with([' ', '>']))
            .count();
        depth -= 1;
        if depth == 0 {
            return Some(&content[..end]);
        }
        place = end + close.len();
    }
}

/// Removes the tags, and reads the few characters that a clean page writes in another way.
fn words(html: &str) -> String {
    let mut text = String::new();
    for (position, piece) in html.split('<').enumerate() {
        let shown = if position == 0 {
            piece
        } else {
            piece.split_once('>').map_or("", |(_, shown)| shown)
        };
        text.push_str(shown);
    }
    text.replace("&nbsp;", " ")
        .replace('\u{a0}', " ")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

/// Reads the digits. A dash and a word for nothing are zero.
fn number(text: &str) -> Option<Decimal> {
    let plain: String = text
        .chars()
        .filter(|sign| !matches!(sign, '$' | ',' | ' ' | '(' | ')' | '%'))
        .collect();
    match plain.to_lowercase().as_str() {
        "-" | "\u{2013}" | "\u{2014}" | "no" | "none" | "nil" | "zero" => Some(Decimal::ZERO),
        "" => None,
        _ => plain.trim_start_matches(['-', '\u{2212}']).parse().ok(),
    }
}

#[test]
fn a_number_is_read_as_the_page_shows_it() {
    let page = r#"<tr><td>(<span><b id="f-1">1,2<span>34</span></b>)</span></td><td>$ <b id="f-2">5.10</b></td><td><b id="f-3">&nbsp;—</b></td></tr>"#;
    let read = |anchor| {
        let found = printed(page, anchor).expect("an element");
        (
            found.digits.expect("a number").to_string(),
            found.is_negative,
        )
    };
    assert_eq!(read("f-1"), ("1234".to_owned(), true));
    assert_eq!(read("f-2"), ("5.10".to_owned(), false));
    assert_eq!(read("f-3"), ("0".to_owned(), false));
    assert_eq!(printed(page, "f-4"), None);
}
