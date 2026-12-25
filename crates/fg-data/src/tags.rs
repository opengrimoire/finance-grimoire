//! Reads the tags of a clean page, as the pipeline wrote it.

use std::ops::Range;

/// A tag of a clean page.
#[derive(Debug)]
pub(crate) struct Tag<'a> {
    pub(crate) name: &'a str,
    pub(crate) is_end: bool,
    pub(crate) range: Range<usize>,
    pub(crate) text: &'a str,
}

/// Goes through the tags of a clean page. Its text and its values have no `<`, its values have no quotes, and
/// it has no comments.
pub(crate) struct Tags<'a> {
    page: &'a str,
    rest: Range<usize>,
}

impl<'a> Tags<'a> {
    pub(crate) const fn new(page: &'a str, rest: Range<usize>) -> Self {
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

pub(crate) fn name_of(tag: &str) -> &str {
    let end = tag.find(|letter: char| !letter.is_ascii_alphanumeric());
    &tag[..end.unwrap_or(tag.len())]
}

/// Lists the attributes of a tag. Each value is a range of the page.
pub(crate) fn attributes<'a>(
    tag: &Tag<'a>,
) -> impl Iterator<Item = (&'a str, Range<usize>)> + use<'a> {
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
pub(crate) fn plain(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
}
