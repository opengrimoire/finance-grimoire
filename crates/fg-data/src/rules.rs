//! The files that people edit by hand: the companies, the measures and the splits.

use std::path::{Path, PathBuf};
use std::{fs, io};

use fg_core::fact::Source;
use fg_core::market::ShareClass;
use fg_core::measures::Measures;
use fg_core::split::Split;
use jiff::civil::Date;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::hash::sha256;

/// Form of the files that the app reads. An app refuses a file with a higher number.
pub const RULES_VERSION: u32 = 5;
/// Names of the files that the app needs beside the numbers.
pub const RULES: [&str; 3] = ["companies.toml", "measures.toml", "splits.toml"];
/// The same files as they were when this app was built.
const BUILT_IN: [&str; 3] = [
    include_str!("../../../data/companies.toml"),
    include_str!("../../../data/measures.toml"),
    include_str!("../../../data/splits.toml"),
];

/// Why one of the files could not be used.
#[derive(Debug, Error)]
pub enum RulesError {
    /// The file cannot be read.
    #[error("{path}: {source}")]
    File {
        /// The file.
        path: PathBuf,
        /// What happened.
        source: io::Error,
    },
    /// The file has another shape than expected.
    #[error("{path}: {source}")]
    Shape {
        /// The file.
        path: PathBuf,
        /// Where the mistake is.
        source: Box<toml::de::Error>,
    },
    /// The file is for a newer app.
    #[error("{path}: the file has version {version}, which needs a newer app")]
    Newer {
        /// The file.
        path: PathBuf,
        /// Its version.
        version: u32,
    },
    /// The rules contradict each other.
    #[error("{path}: {}", .mistakes.join("; "))]
    Mistakes {
        /// The file.
        path: PathBuf,
        /// One sentence for each mistake.
        mistakes: Vec<String>,
    },
}

/// The companies of the app.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Companies {
    /// Form of the file.
    pub version: u32,
    /// First fiscal year with all reports.
    pub first_fiscal_year: i16,
    /// In the order of the file.
    #[serde(rename = "company")]
    pub companies: Vec<Company>,
}

/// What the numbers of a company are compared with before the maintainer signs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    /// With the numbers that the SEC read from each filing, and with each other.
    SecondReading,
    /// With each other, and each year also with the numbers that the SEC read from the annual report that the
    /// company sends there.
    AnnualReading,
    /// Only with each other: each total with its lines, and each year with its quarters.
    OwnNumbers,
}

/// A company, with what no filing states in one place.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Company {
    /// Short name, also of its folder.
    pub id: String,
    /// Name that people know.
    pub name: String,
    /// Country of its stock exchange, with the two letters of ISO 3166.
    pub country: String,
    /// Identifiers at the SEC, with the oldest first. A company that does not file there has none.
    #[serde(default)]
    pub ciks: Vec<Filer>,
    /// Key of the company at the CNBV of Mexico, if it files there.
    #[serde(default)]
    pub cnbv: Option<String>,
    /// The source that also publishes what it read from the annual reports of the company. A company of another
    /// country with shares in the United States sends its annual report to the SEC.
    #[serde(default)]
    pub annual_reading: Option<Source>,
    /// Stock exchange.
    pub exchange: String,
    /// Month near whose end the fiscal year ends, from 1 to 12.
    pub fiscal_year_end_month: i8,
    /// What it does.
    pub industry: Industry,
    /// Classes of common stock.
    pub shares: Vec<ShareClass>,
}

/// An identifier at the SEC and the filing dates for which it is valid.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filer {
    /// The identifier.
    pub cik: i64,
    /// First day.
    pub from: Option<Date>,
    /// Last day.
    pub until: Option<Date>,
}

impl Company {
    /// Returns the name of the folder that Scriptorium gives to the company for a source. The filings of the
    /// SEC come from the pipeline of this repository, so they have no such folder.
    #[must_use]
    pub fn key_at(&self, source: Source) -> Option<&str> {
        match source {
            Source::Sec => None,
            Source::Cnbv => self.cnbv.as_deref(),
        }
    }

    /// Tells whether a second reading of the numbers of the company exists, to compare with. Only the SEC
    /// publishes the numbers that it read from each filing.
    #[must_use]
    pub fn has_second_reading(&self) -> bool {
        !self.ciks.is_empty()
    }

    /// Returns what the numbers of the company are compared with.
    #[must_use]
    pub fn comparison(&self) -> Comparison {
        if self.has_second_reading() {
            Comparison::SecondReading
        } else if self.annual_reading.is_some() {
            Comparison::AnnualReading
        } else {
            Comparison::OwnNumbers
        }
    }
}

/// What a company does. The name comes from the code of the SEC, if the company has one.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Industry {
    /// Code of the industry at the SEC (SIC).
    #[serde(default)]
    pub sic: Option<u16>,
    /// Name in English.
    pub en: String,
    /// Name in Spanish.
    pub es: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Splits {
    #[serde(rename = "version")]
    _version: u32,
    #[serde(default, rename = "split")]
    splits: Vec<Split>,
}

/// Only the version, which never changes its place.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

/// All files that the app needs beside the numbers.
#[derive(Clone, Debug)]
pub struct Rules {
    /// The companies.
    pub companies: Companies,
    /// The measures, checked.
    pub measures: Measures,
    /// The splits.
    pub splits: Vec<Split>,
    /// Hash of the files. Numbers that were calculated with other rules are out of date.
    pub hash: String,
}

impl Rules {
    /// Understands the texts of the files, in the order of [`RULES`].
    ///
    /// # Errors
    ///
    /// Fails if a text needs a newer app, has another shape than expected or contradicts itself.
    pub fn parse(texts: [&str; 3]) -> Result<Self, RulesError> {
        let [companies, measures, splits] = RULES.map(Path::new);
        Ok(Self {
            companies: parse_companies(companies, texts[0])?,
            measures: parse_measures(measures, texts[1])?,
            splits: parse_splits(splits, texts[2])?,
            hash: sha256(
                texts
                    .map(|text| sha256(text.as_bytes()))
                    .concat()
                    .as_bytes(),
            ),
        })
    }

    /// Returns the rules of this build. The app uses them as long as it has no signed ones.
    ///
    /// # Errors
    ///
    /// Fails only if the build has wrong rules, which a test refuses.
    pub fn built_in() -> Result<Self, RulesError> {
        Self::parse(BUILT_IN)
    }
}

/// Reads `companies.toml`.
///
/// # Errors
///
/// Fails if the file cannot be read or has another shape than expected.
pub fn read_companies(path: &Path) -> Result<Companies, RulesError> {
    parse_companies(path, &read_text(path)?)
}

/// Understands the text of `companies.toml`. The path is only for messages.
fn parse_companies(path: &Path, text: &str) -> Result<Companies, RulesError> {
    parse_versioned(path, text)
}

/// Reads `measures.toml` and checks that its rules fit together.
///
/// # Errors
///
/// Fails if the file cannot be read, has another shape than expected or contradicts itself.
pub fn read_measures(path: &Path) -> Result<Measures, RulesError> {
    parse_measures(path, &read_text(path)?)
}

/// Understands the text of `measures.toml` and checks that its rules fit together. The path is only for
/// messages.
fn parse_measures(path: &Path, text: &str) -> Result<Measures, RulesError> {
    let measures: Measures = parse_versioned(path, text)?;
    measures
        .validate()
        .map_err(|mistakes| RulesError::Mistakes {
            path: path.to_owned(),
            mistakes,
        })?;
    Ok(measures)
}

/// Reads `splits.toml`.
///
/// # Errors
///
/// Fails if the file cannot be read or has another shape than expected.
pub fn read_splits(path: &Path) -> Result<Vec<Split>, RulesError> {
    parse_splits(path, &read_text(path)?)
}

/// Understands the text of `splits.toml`. The path is only for messages.
fn parse_splits(path: &Path, text: &str) -> Result<Vec<Split>, RulesError> {
    Ok(parse_versioned::<Splits>(path, text)?.splits)
}

/// Reads any file of the rules.
///
/// # Errors
///
/// Fails if the file cannot be read or has another shape than expected.
pub fn read_rules<T: DeserializeOwned>(path: &Path) -> Result<T, RulesError> {
    parse(path, &read_text(path)?)
}

fn read_text(path: &Path) -> Result<String, RulesError> {
    fs::read_to_string(path).map_err(|source| RulesError::File {
        path: path.to_owned(),
        source,
    })
}

/// Looks at the version first, because a newer form can have keys that this app does not know.
fn parse_versioned<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T, RulesError> {
    let Version { version } = parse(path, text)?;
    if version > RULES_VERSION {
        return Err(RulesError::Newer {
            path: path.to_owned(),
            version,
        });
    }
    parse(path, text)
}

fn parse<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T, RulesError> {
    toml::from_str(text).map_err(|source| RulesError::Shape {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use fg_core::fact::Source;

    use super::{
        BUILT_IN, Comparison, RULES_VERSION, Rules, RulesError, read_companies, read_measures,
        read_splits,
    };

    fn rules(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data")
            .join(name)
    }

    /// Writes a file that only this test uses, and reads it.
    fn with_file<T>(name: &str, text: &str, read: fn(&Path) -> T) -> T {
        let path =
            std::env::temp_dir().join(format!("fg-rules-{}-{name}.toml", std::process::id()));
        std::fs::write(&path, text).expect("a writable folder for tests");
        let result = read(&path);
        std::fs::remove_file(&path).expect("the file of the test");
        result
    }

    #[test]
    fn the_rules_of_the_repository_fit_together() {
        let companies = read_companies(&rules("companies.toml")).expect("valid companies");
        let measures = read_measures(&rules("measures.toml")).expect("valid measures");
        let splits = read_splits(&rules("splits.toml")).expect("valid splits");
        let known: BTreeSet<&str> = companies
            .companies
            .iter()
            .map(|company| company.id.as_str())
            .collect();
        assert_eq!(known.len(), companies.companies.len());
        for company in &companies.companies {
            let classes = &company.shares;
            let listed = |name: &str| {
                classes
                    .iter()
                    .any(|class| class.class == name && class.ticker.is_some())
            };
            for class in classes {
                let name = (&company.id, &class.class);
                assert_eq!(class.member.is_some(), classes.len() > 1, "{name:?}");
                match &class.price_of {
                    Some(other) => assert!(class.ticker.is_none() && listed(other), "{name:?}"),
                    None => assert!(class.ticker.is_some(), "{name:?}"),
                }
            }
        }
        let mut seen = BTreeSet::new();
        for exception in &measures.exceptions {
            let name = (exception.company.as_str(), exception.measure.as_str());
            assert!(known.contains(name.0), "unknown company: {name:?}");
            assert!(seen.insert(name), "two exceptions: {name:?}");
            assert!(!exception.reason.is_empty(), "no reason: {name:?}");
        }
        // Each rule names a report of the regulator of its company.
        let addresses = measures
            .exceptions
            .iter()
            .map(|exception| (&exception.company, &exception.filing))
            .chain(splits.iter().map(|split| (&split.company, &split.filing)));
        for (id, address) in addresses {
            let company = companies
                .companies
                .iter()
                .find(|company| &company.id == id)
                .expect("known company");
            let regulator = match company.cnbv {
                Some(_) => "https://stivconsultasexternas.cnbv.gob.mx/Detalle.aspx?enc=",
                None => "https://www.sec.gov/Archives/edgar/data/",
            };
            assert!(address.starts_with(regulator), "not a filing: {address}");
        }
        for split in &splits {
            assert!(known.contains(split.company.as_str()), "{}", split.company);
        }
    }

    #[test]
    fn only_a_company_of_the_sec_has_a_second_reading() {
        let companies = read_companies(&rules("companies.toml")).expect("valid companies");
        let comparison = |id: &str| {
            companies
                .companies
                .iter()
                .find(|company| company.id == id)
                .expect("a company")
                .comparison()
        };
        assert_eq!(comparison("aapl"), Comparison::SecondReading);
        assert_eq!(comparison("amx"), Comparison::AnnualReading);
        assert_eq!(comparison("walmex"), Comparison::OwnNumbers);
    }

    #[test]
    fn a_reading_of_the_annual_reports_is_only_for_a_company_of_another_source() {
        let companies = read_companies(&rules("companies.toml")).expect("valid companies");
        for company in &companies.companies {
            if let Some(reading) = company.annual_reading {
                assert_eq!(reading, Source::Sec, "{}", company.id);
                assert!(company.ciks.is_empty(), "{}", company.id);
                assert!(company.cnbv.is_some(), "{}", company.id);
            }
        }
    }

    #[test]
    fn the_rules_of_the_build_are_valid() {
        let rules = Rules::built_in().expect("valid rules");
        assert_eq!(rules.hash.len(), 64);
        let mut texts = BUILT_IN;
        texts[2] = "version = 1\n";
        assert_ne!(Rules::parse(texts).expect("valid rules").hash, rules.hash);
    }

    #[test]
    fn a_misspelled_key_is_an_error() {
        let text =
            "version = 1\n[[measure]]\nid = \"revenue\"\nstatment = \"income\"\nkind = \"flow\"\n";
        let result = with_file("shape", text, read_measures);
        assert!(matches!(result, Err(RulesError::Shape { .. })));
    }

    #[test]
    fn newer_rules_are_recognized_even_if_their_form_changed() {
        let newer = RULES_VERSION + 1;
        let text = &format!(
            "version = {newer}
[new]
key = 1
"
        );
        let results = [
            with_file("newer-a", text, |path| read_companies(path).err()),
            with_file("newer-b", text, |path| read_measures(path).err()),
            with_file("newer-c", text, |path| read_splits(path).err()),
        ];
        for result in results {
            assert!(matches!(result, Some(RulesError::Newer { version, .. }) if version == newer));
        }
    }

    #[test]
    fn rules_that_contradict_each_other_are_an_error() {
        let text = "version = 1
[[standard]]
id = \"us-gaap\"
namespaces = [\"/us-gaap/\"]
[[measure]]
id = \"assets\"
statement = \"balance\"
kind = \"balance\"
tags.ifrs = [\"Assets\"]
formula = { plus = [\"debt\"] }
[[exception]]
company = \"acme\"
measure = \"cash\"
reason = \"test\"
filing = \"https://www.sec.gov/\"
";
        let Err(RulesError::Mistakes { mistakes, .. }) = with_file("mistakes", text, read_measures)
        else {
            panic!("the file has three mistakes");
        };
        assert_eq!(mistakes.len(), 3, "{mistakes:?}");
    }

    #[test]
    fn a_missing_file_is_an_error_with_its_path() {
        let result = read_splits(Path::new("does-not-exist.toml"));
        let Err(error @ RulesError::File { .. }) = result else {
            panic!("there is no such file");
        };
        assert!(error.to_string().contains("does-not-exist.toml"));
    }
}
