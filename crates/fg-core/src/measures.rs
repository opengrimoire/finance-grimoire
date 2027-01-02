//! What each standardized measure means: which tags hold it, and how it is calculated without them.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::calendar::Slot;
use crate::fact::Statement;

/// How a measure behaves over time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// It adds up over time, for example revenue.
    Flow,
    /// It is measured at one moment, for example cash.
    Balance,
    /// It belongs to a period and does not add up, for example earnings per share.
    Average,
}

/// What a measure counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quantity {
    /// An amount of money.
    #[default]
    Money,
    /// A number of shares.
    Shares,
    /// Money for each share.
    PerShare,
}

impl Quantity {
    /// Tells whether a unit of a filing, such as `USD/shares`, counts this.
    #[must_use]
    pub fn has_unit(self, unit: &str) -> bool {
        let currency = |text: &str| text.len() == 3 && text.bytes().all(|b| b.is_ascii_uppercase());
        match self {
            Self::Money => currency(unit),
            Self::Shares => unit == "shares",
            Self::PerShare => unit.strip_suffix("/shares").is_some_and(currency),
        }
    }
}

/// Where a filing must show a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// On a line of the statement of the measure.
    #[default]
    Face,
    /// Anywhere in the filing.
    Note,
    /// On the cover. It is dated some days before the filing, and it counts for the end of the period.
    Cover,
}

/// One number of a filing.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "TermText")]
pub struct Term {
    /// Name of the number.
    pub tag: String,
    /// Other names that the filings gave to the same line.
    pub also: Vec<String>,
    /// It counts with the opposite sign.
    pub minus: bool,
    /// Some filings show it with the wrong sign. It is never negative.
    pub either_sign: bool,
    /// The sum is complete without it.
    pub optional: bool,
    /// Where the filing must show it.
    pub origin: Origin,
    /// Pairs `axis=member` separated by `|`. Empty for the whole company.
    pub dimensions: String,
    /// It only counts for periods that end on this day or later.
    pub since: Option<Date>,
    /// It only counts in filings from before this day, for a line that later filings define in another way.
    pub filed_before: Option<Date>,
}

/// A term as the file has it: only its tag, or a table.
#[derive(Deserialize)]
#[serde(untagged)]
enum TermText {
    Tag(String),
    Table(TermTable),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TermTable {
    tag: String,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    minus: bool,
    #[serde(default)]
    either_sign: bool,
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    origin: Origin,
    #[serde(default)]
    dimensions: String,
    #[serde(default)]
    since: Option<Date>,
    #[serde(default)]
    filed_before: Option<Date>,
}

impl Term {
    /// Lists all names of the number, with the usual one first.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(&self.tag)
            .chain(&self.also)
            .map(String::as_str)
    }
}

impl From<TermText> for Term {
    fn from(text: TermText) -> Self {
        match text {
            TermText::Tag(tag) => Self {
                tag,
                also: Vec::new(),
                minus: false,
                either_sign: false,
                optional: false,
                origin: Origin::Face,
                dimensions: String::new(),
                since: None,
                filed_before: None,
            },
            TermText::Table(table) => Self {
                tag: table.tag,
                also: table.also,
                minus: table.minus,
                either_sign: table.either_sign,
                optional: table.optional,
                origin: table.origin,
                dimensions: table.dimensions,
                since: table.since,
                filed_before: table.filed_before,
            },
        }
    }
}

/// Numbers of one filing that make a measure together.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "AlternativeText")]
pub struct Alternative(pub Vec<Term>);

/// An alternative as the file has it: one term, or a list to add.
#[derive(Deserialize)]
#[serde(untagged)]
enum AlternativeText {
    Sum(Vec<Term>),
    One(Term),
}

impl From<AlternativeText> for Alternative {
    fn from(text: AlternativeText) -> Self {
        match text {
            AlternativeText::Sum(terms) => Self(terms),
            AlternativeText::One(term) => Self(vec![term]),
        }
    }
}

/// How a measure is calculated from others when no filing reports it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Combination {
    /// Measures to add.
    pub plus: Vec<String>,
    /// Measures to take away.
    #[serde(default)]
    pub minus: Vec<String>,
    /// Measures of both lists that may be missing. The result is right without them.
    #[serde(default)]
    pub optional: BTreeSet<String>,
    /// The result is what the other lines leave of a total. It takes in the lines that the company does
    /// not report.
    #[serde(default)]
    pub rest: bool,
}

/// One standardized measure.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    /// Name in the code and in the data, for example `revenue`.
    pub id: String,
    /// Statement that has it.
    pub statement: Statement,
    /// Another statement that shows it too. The cash flow starts with the net income.
    #[serde(default)]
    pub also_in: Option<Statement>,
    /// How it behaves over time.
    pub kind: Kind,
    /// What it counts.
    #[serde(default)]
    pub quantity: Quantity,
    /// Ways to read it from a filing, by the accounting standard of the filing, with the best one first.
    #[serde(default)]
    pub tags: BTreeMap<String, Vec<Alternative>>,
    /// A statement without this line says that there was none of it, for example a dividend.
    #[serde(default)]
    pub none_when_absent: bool,
    /// How to calculate it when it cannot be read.
    #[serde(default)]
    pub formula: Option<Combination>,
}

/// A mistake of a company that gives a number in another unit than the filing says, such as a number in
/// millions that is tagged as a number of units. It has one limit, `below` or `above`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MistakenUnit {
    /// Only numbers smaller than this one have the mistake. The factor is above 1.
    #[serde(default)]
    pub below: Option<Decimal>,
    /// Only numbers larger than this one have the mistake. The factor is between 0 and 1.
    #[serde(default)]
    pub above: Option<Decimal>,
    /// What the number must be multiplied by.
    pub factor: Decimal,
}

impl MistakenUnit {
    /// Tells whether a number has the mistake. Its sign does not count, and a zero never has it.
    pub fn has(&self, number: Decimal) -> bool {
        let size = number.abs();
        match (self.below, self.above) {
            (Some(below), None) => !number.is_zero() && size < below,
            (None, Some(above)) => size > above,
            _ => false,
        }
    }

    /// Tells whether the limit and the factor go together.
    fn is_sound(&self) -> bool {
        let (zero, one) = (Decimal::ZERO, Decimal::ONE);
        match (self.below, self.above) {
            (Some(below), None) => below > zero && self.factor > one,
            (None, Some(above)) => above > zero && self.factor > zero && self.factor < one,
            _ => false,
        }
    }
}

/// A quarter for which a filing gives a wrong number.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrongQuarter {
    /// Accession number of the filing.
    pub accession: String,
    /// Fiscal year.
    pub year: i16,
    /// Quarter, from 1 to 4.
    pub quarter: u8,
}

/// Another rule for one company.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    /// Identifier of the company.
    pub company: String,
    /// Measure that the rule replaces.
    pub measure: String,
    /// The company has no such item.
    #[serde(default)]
    pub absent: bool,
    /// Ways to read it that go before the usual ones.
    #[serde(default)]
    pub tags: Vec<Alternative>,
    /// Do not use the usual ways to read it.
    #[serde(default)]
    pub only: bool,
    /// Replaces the usual formula.
    #[serde(default)]
    pub formula: Option<Combination>,
    /// Some filings give the number in another unit than they say.
    #[serde(default)]
    pub mistaken_unit: Option<MistakenUnit>,
    /// Numbers that are not used, because the filing gives another number than the line says.
    #[serde(default)]
    pub wrong: Vec<WrongQuarter>,
    /// Why the company needs it.
    pub reason: String,
    /// Address of a filing that shows it.
    pub filing: String,
}

/// An accounting standard, with the lists of tags that all its companies share.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountingStandard {
    /// Name that the numbers give, for example `us-gaap` or `ifrs`.
    pub id: String,
    /// A part of the namespace of each shared list. Every version of a list has its own namespace.
    pub namespaces: Vec<String>,
}

impl AccountingStandard {
    /// Tells whether a namespace is one of the shared lists of tags.
    #[must_use]
    pub fn shares(&self, namespace: &str) -> bool {
        self.namespaces
            .iter()
            .any(|part| namespace.contains(part.as_str()))
    }
}

/// The file with all measures.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measures {
    /// Form of the file. An older app refuses a higher number.
    pub version: u32,
    /// The accounting standards that the measures can read.
    #[serde(rename = "standard")]
    pub standards: Vec<AccountingStandard>,
    /// The measures in the order of the statements.
    #[serde(rename = "measure")]
    pub measures: Vec<Measure>,
    /// Rules of single companies.
    #[serde(rename = "exception", default)]
    pub exceptions: Vec<Exception>,
}

/// A measure with the exceptions of one company applied.
#[derive(Clone, Debug)]
pub(crate) struct Resolved {
    pub measure: Measure,
    /// The company has no such item.
    pub absent: bool,
    /// Alternatives of the company. They go first, and they may use tags that the company invented.
    pub own: Vec<Alternative>,
    /// The company does not use the usual alternatives.
    pub only: bool,
    /// Mistake of some filings, with the address of one that shows it.
    pub mistaken_unit: Option<(MistakenUnit, String)>,
    /// Numbers that are not used.
    pub wrong: Vec<WrongQuarter>,
}

impl Resolved {
    /// Returns the factor that corrects a number, if the filing gives it in a wrong unit.
    pub fn correction(&self, number: Decimal) -> Option<Decimal> {
        self.mistaken_unit
            .as_ref()
            .filter(|(mistake, _)| mistake.has(number))
            .map(|(mistake, _)| mistake.factor)
    }

    /// Tells whether a filing gives a wrong number for a period.
    pub fn is_wrong(&self, accession: &str, slot: Slot) -> bool {
        self.wrong.iter().any(|wrong| {
            wrong.accession == accession && Slot::quarter(wrong.year, wrong.quarter) == slot
        })
    }

    /// Lists the ways to read the measure from a filing of an accounting standard, with the best one first.
    /// A standard without a list leaves only the alternatives of the company.
    pub fn alternatives(&self, standard: &str) -> impl Iterator<Item = &Alternative> {
        let usual = self.measure.tags.get(standard).filter(|_| !self.only);
        self.own.iter().chain(usual.into_iter().flatten())
    }

    /// Lists every tag that some alternative reads, in any standard.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.own
            .iter()
            .chain(self.measure.tags.values().flatten())
            .flat_map(|alternative| &alternative.0)
            .flat_map(Term::names)
    }

    /// Tells whether an alternative may read a tag. `shared` says that all companies of the standard have
    /// the tag. Only an alternative of the company reads a tag that the company invented.
    pub fn accepts(&self, alternative: usize, term: &Term, shared: bool) -> bool {
        alternative < self.own.len() || shared || term.origin == Origin::Cover
    }
}

impl Measures {
    /// Returns an accounting standard by the name that the numbers give.
    #[must_use]
    pub fn standard(&self, id: &str) -> Option<&AccountingStandard> {
        self.standards.iter().find(|standard| standard.id == id)
    }

    /// Returns the position of a measure in the list.
    #[must_use]
    pub fn position(&self, id: &str) -> Option<usize> {
        self.measures.iter().position(|measure| measure.id == id)
    }

    /// Finds mistakes in the file: a repeated or unknown name, or a formula that needs itself.
    ///
    /// # Errors
    ///
    /// Returns one sentence for each mistake.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut mistakes = Vec::new();
        let mut names = BTreeSet::new();
        for measure in &self.measures {
            if !names.insert(measure.id.as_str()) {
                mistakes.push(format!("{} is there twice", measure.id));
            }
            if measure.tags.values().all(Vec::is_empty) && measure.formula.is_none() {
                mistakes.push(format!("{} has neither tags nor a formula", measure.id));
            }
            for standard in measure.tags.keys() {
                if self.standard(standard).is_none() {
                    mistakes.push(format!(
                        "{} has tags of {standard}, which is not a standard of the file",
                        measure.id
                    ));
                }
            }
        }
        let mut standards = BTreeSet::new();
        for standard in &self.standards {
            if !standards.insert(standard.id.as_str()) {
                mistakes.push(format!("the standard {} is there twice", standard.id));
            }
            if standard.namespaces.iter().any(String::is_empty) {
                mistakes.push(format!(
                    "the standard {} has an empty namespace, which accepts every tag",
                    standard.id
                ));
            }
        }
        let formulas = self
            .measures
            .iter()
            .filter_map(|measure| Some((&measure.id, measure.formula.as_ref()?)));
        let replaced = self
            .exceptions
            .iter()
            .filter_map(|exception| Some((&exception.measure, exception.formula.as_ref()?)));
        for (id, formula) in formulas.chain(replaced) {
            if formula
                .plus
                .iter()
                .all(|input| formula.optional.contains(input))
            {
                mistakes.push(format!(
                    "the formula of {id} needs an input that is not optional"
                ));
            }
            for input in formula.plus.iter().chain(&formula.minus) {
                if !names.contains(input.as_str()) {
                    mistakes.push(format!(
                        "the formula of {id} uses {input}, which does not exist"
                    ));
                }
            }
            for input in &formula.optional {
                if !formula.plus.contains(input) && !formula.minus.contains(input) {
                    mistakes.push(format!("the formula of {id} does not use {input}"));
                }
            }
        }
        for exception in &self.exceptions {
            if !names.contains(exception.measure.as_str()) {
                mistakes.push(format!("an exception names {}", exception.measure));
            }
            if let Some(mistake) = &exception.mistaken_unit
                && !mistake.is_sound()
            {
                mistakes.push(format!(
                    "the mistaken unit of {} ({}) needs one limit above 0, with a factor above 1 for `below` or a factor between 0 and 1 for `above`",
                    exception.measure, exception.company
                ));
            }
        }
        let companies: BTreeSet<&str> = self
            .exceptions
            .iter()
            .map(|exception| exception.company.as_str())
            .chain([""])
            .collect();
        for company in companies {
            let resolved = self.resolve(company);
            let needs: BTreeMap<&str, Vec<&str>> = resolved
                .iter()
                .map(|entry| (entry.measure.id.as_str(), inputs(&entry.measure)))
                .collect();
            for id in needs.keys() {
                if reaches(&needs, id, id, &mut BTreeSet::new()) {
                    mistakes.push(format!("the formula of {id} needs {id} ({company})"));
                }
            }
        }
        if mistakes.is_empty() {
            Ok(())
        } else {
            Err(mistakes)
        }
    }

    /// Applies the exceptions of a company.
    pub(crate) fn resolve(&self, company: &str) -> Vec<Resolved> {
        self.measures
            .iter()
            .map(|measure| {
                let mut entry = Resolved {
                    measure: measure.clone(),
                    absent: false,
                    own: Vec::new(),
                    only: false,
                    mistaken_unit: None,
                    wrong: Vec::new(),
                };
                for exception in &self.exceptions {
                    if exception.company != company || exception.measure != measure.id {
                        continue;
                    }
                    entry.absent |= exception.absent;
                    entry.own.splice(0..0, exception.tags.iter().cloned());
                    entry.only |= exception.only;
                    if let Some(mistake) = &exception.mistaken_unit {
                        entry.mistaken_unit = Some((mistake.clone(), exception.filing.clone()));
                    }
                    entry.wrong.extend(exception.wrong.iter().cloned());
                    if exception.formula.is_some() {
                        entry.measure.formula.clone_from(&exception.formula);
                    }
                }
                entry
            })
            .collect()
    }
}

/// Returns the measures that a formula needs.
fn inputs(measure: &Measure) -> Vec<&str> {
    measure
        .formula
        .iter()
        .flat_map(|formula| formula.plus.iter().chain(&formula.minus))
        .map(String::as_str)
        .collect()
}

/// Tells whether the inputs of `from`, or their inputs, contain `target`.
fn reaches<'a>(
    needs: &BTreeMap<&'a str, Vec<&'a str>>,
    from: &str,
    target: &str,
    seen: &mut BTreeSet<&'a str>,
) -> bool {
    needs.get(from).is_some_and(|inputs| {
        inputs.iter().any(|input| {
            *input == target || (seen.insert(input) && reaches(needs, input, target, seen))
        })
    })
}
