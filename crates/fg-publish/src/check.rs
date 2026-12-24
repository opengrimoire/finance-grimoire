//! Compares each number with the text at its place in the clean page.

use std::collections::HashMap;

use rust_decimal::Decimal;

/// Elements without an end tag in a clean page.
const VOID: [&str; 4] = ["br", "col", "hr", "wbr"];

/// Returns the digits that the page shows inside each element with an identifier.
#[must_use]
pub fn shown_digits(page: &str) -> HashMap<&str, String> {
    const START: &str = " id=\"";
    page.match_indices(START)
        .filter_map(|(at, _)| {
            let (anchor, rest) = page[at + START.len()..].split_once('"')?;
            let (_, inside) = rest.split_once('>')?;
            Some((anchor, digits_inside(inside)))
        })
        .collect()
}

/// Reads the digits up to the end of an element whose start tag is already behind.
fn digits_inside(mut rest: &str) -> String {
    let mut digits = String::new();
    let mut depth = 1;
    while depth > 0 {
        let (text, after) = rest.split_once('<').unwrap_or((rest, ""));
        digits.extend(text.chars().filter(char::is_ascii_digit));
        let Some((tag, after)) = after.split_once('>') else {
            break;
        };
        let name = tag.split(' ').next().unwrap_or_default();
        if name.starts_with('/') {
            depth -= 1;
        } else if !VOID.contains(&name) {
            depth += 1;
        }
        rest = after;
    }
    digits
}

/// Tells whether the shown digits can be the number. The scale is not in the text, so zeros at both
/// ends do not count. A dash or a word, such as `none`, has no digits.
#[must_use]
pub fn fits(value: Decimal, shown: &str) -> bool {
    let value = value.to_string().replace(['-', '.'], "");
    shown.is_empty() || shown.trim_matches('0') == value.trim_matches('0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_a_cell_is_compared_with_its_number() {
        let page = "<p>9 <span id=\"a\">$ <b style=\"x\">(2,7</b><br>45</span>) 8</p>\
                    <td id=\"b\">&mdash;</td><td id=\"c\">24.10</td>";
        let shown = shown_digits(page);
        assert_eq!(shown["a"], "2745");
        assert_eq!(shown["b"], "");
        for (value, digits, expected) in [
            (Decimal::from(-2_745_000), "2745", true),
            (Decimal::new(241, 3), &shown["c"], true),
            (Decimal::ZERO, "", true),
            (Decimal::from(2_746_000), "2745", false),
            (Decimal::ZERO, "5", false),
        ] {
            assert_eq!(fits(value, digits), expected, "{value} {digits}");
        }
    }
}
