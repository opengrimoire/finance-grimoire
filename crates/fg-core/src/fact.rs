//! What companies reported, exactly as they reported it.

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// One of the three main statements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Statement {
    /// Income statement.
    Income,
    /// Balance sheet.
    Balance,
    /// Cash flow statement.
    CashFlow,
}

impl Statement {
    /// All statements, in their usual order.
    pub const ALL: [Self; 3] = [Self::Income, Self::Balance, Self::CashFlow];

    /// Returns the name in the data files.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Balance => "balance",
            Self::CashFlow => "cash_flow",
        }
    }

    /// Reads a name of the data files.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|statement| statement.name() == name)
    }
}

/// How precisely the place of a number is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    /// The document itself marks the number.
    Inline,
    /// An older document, with one safe match.
    Matched,
    /// A later filing marks the same value of the same period.
    Later,
    /// Only the statement or the document is known.
    Statement,
}

impl PlaceKind {
    /// All kinds, from the most precise to the least.
    pub const ALL: [Self; 4] = [Self::Inline, Self::Matched, Self::Later, Self::Statement];

    /// Returns the name in the data files.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Matched => "matched",
            Self::Later => "later",
            Self::Statement => "statement",
        }
    }

    /// Reads a name of the data files.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Where a filing was published.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The Securities and Exchange Commission of the United States.
    #[default]
    Sec,
    /// The Comisión Nacional Bancaria y de Valores of Mexico.
    Cnbv,
}

impl Source {
    /// All sources.
    pub const ALL: [Self; 2] = [Self::Sec, Self::Cnbv];

    /// Longest identifier that the CNBV gives to a report.
    const LONGEST_CNBV_NUMBER: usize = 12;

    /// Returns the name in the data files.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sec => "sec",
            Self::Cnbv => "cnbv",
        }
    }

    /// Reads a name of the data files.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.name() == name)
    }

    /// Tells whether a document of the source opens at its address at any time. The CNBV shows a report only
    /// after a search in its portal, so the app offers no link to it.
    #[must_use]
    pub fn opens(self) -> bool {
        matches!(self, Self::Sec)
    }

    /// Tells whether the text has the form of the identifiers that the source gives to its filings.
    ///
    /// The identifier is also the name of a folder, so it has only digits and hyphens.
    #[must_use]
    pub fn names_filing(self, text: &str) -> bool {
        match self {
            Self::Sec => {
                text.len() == 20
                    && text
                        .bytes()
                        .enumerate()
                        .all(|(position, byte)| match position {
                            10 | 13 => byte == b'-',
                            _ => byte.is_ascii_digit(),
                        })
            }
            Self::Cnbv => {
                (1..=Self::LONGEST_CNBV_NUMBER).contains(&text.len())
                    && text.bytes().all(|byte| byte.is_ascii_digit())
            }
        }
    }

    /// Tells whether the documents of a filing are pages that the app shows. The other sources publish a file
    /// of data without a page.
    #[must_use]
    pub fn has_pages(self) -> bool {
        match self {
            Self::Sec => true,
            Self::Cnbv => false,
        }
    }
}

/// Where a document shows a fact.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Place {
    /// How precise the place is.
    pub kind: PlaceKind,
    /// Filing that has the document. It differs from the filing of the fact only for
    /// [`PlaceKind::Later`].
    pub accession: String,
    /// Name of the document.
    pub document: String,
    /// Identifier of the element in the published page, if it is known.
    pub anchor: Option<String>,
}

/// The filing that a row comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FilingKey {
    /// Where it was published.
    pub source: Source,
    /// Identifier of the filer at the SEC. A filing of another source has none.
    pub cik: Option<i64>,
    /// Identifier that the source gives to the filing.
    pub accession: String,
    /// For example `10-K`, or `4D` for an audited fourth quarter in Mexico.
    pub form: String,
    /// Day on which the numbers became public.
    pub filed: Date,
}

/// One number or text that a company reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    /// Where it was reported.
    pub filing: FilingKey,
    /// Accounting standard, for example `us-gaap`.
    pub standard: String,
    /// Taxonomy of the tag.
    pub namespace: String,
    /// What the fact is.
    pub tag: String,
    /// Pairs `axis=member` separated by `|`. Empty for the whole company.
    pub dimensions: String,
    /// For example `USD` or `USD/shares`. A text has none.
    pub unit: Option<String>,
    /// First day of the period. A value at one moment has none.
    pub period_start: Option<Date>,
    /// Last day of the period, or the moment itself.
    pub period_end: Date,
    /// The exact number. A text has none, and neither has a number reported as nil.
    pub value: Option<Decimal>,
    /// A short text. A long one stays only in the document.
    pub text: Option<String>,
    /// Reported precision: `-6` means millions, and none means exact.
    pub decimals: Option<i32>,
    /// Power of ten that the document leaves out, for example 6 for millions.
    pub scale: i32,
    /// Main statement whose table shows the fact.
    pub statement: Option<Statement>,
    /// Where to find it.
    pub place: Place,
}

/// One line of a statement, in the order of the company.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Where it was reported.
    pub filing: FilingKey,
    /// Identifier of the statement in the filing.
    pub role: String,
    /// Title of the statement.
    pub title: String,
    /// Which main statement it is, if any.
    pub statement: Option<Statement>,
    /// Order of the line in the statement.
    pub position: i32,
    /// Level of indentation.
    pub depth: i32,
    /// Taxonomy of the tag.
    pub namespace: String,
    /// What the line shows.
    pub tag: String,
    /// Text of the line.
    pub label: String,
    /// The line has no numbers.
    pub heading: bool,
    /// The document shows the number with the opposite sign.
    pub negated: bool,
    /// The line is a sum of the lines above it.
    pub total: bool,
}
