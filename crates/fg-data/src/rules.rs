//! The files that people edit by hand: the companies, the measures and the splits.

use std::path::{Path, PathBuf};
use std::{fs, io};

use fg_core::measures::Measures;
use fg_core::split::Split;
use jiff::civil::Date;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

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
    /// First fiscal year with all reports.
    pub first_fiscal_year: i16,
    /// In the order of the file.
    #[serde(rename = "company")]
    pub companies: Vec<Company>,
}

/// A company, with what no filing states in one place.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Company {
    /// Short name, also of its folder.
    pub id: String,
    /// Name that people know.
    pub name: String,
    /// Identifiers at the SEC, with the oldest first.
    pub ciks: Vec<Filer>,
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

/// The industry that the SEC gives to a company.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Industry {
    /// Code of the industry.
    pub sic: u16,
    /// Name in English.
    pub en: String,
    /// Name in Spanish.
    pub es: String,
}

/// A class of common stock.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareClass {
    /// For example `A`, or `common` if there is only one.
    pub class: String,
    /// Symbol at the exchange, if the class is listed.
    pub ticker: Option<String>,
    /// Listed class whose price it uses.
    pub price_of: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Splits {
    #[serde(default, rename = "split")]
    splits: Vec<Split>,
}

/// Reads `companies.toml`.
///
/// # Errors
///
/// Fails if the file cannot be read or has another shape than expected.
pub fn read_companies(path: &Path) -> Result<Companies, RulesError> {
    read_rules(path)
}

/// Reads `measures.toml` and checks that its rules fit together.
///
/// # Errors
///
/// Fails if the file cannot be read, has another shape than expected or contradicts itself.
pub fn read_measures(path: &Path) -> Result<Measures, RulesError> {
    let measures: Measures = read_rules(path)?;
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
    Ok(read_rules::<Splits>(path)?.splits)
}

/// Reads any file of the rules.
///
/// # Errors
///
/// Fails if the file cannot be read or has another shape than expected.
pub fn read_rules<T: DeserializeOwned>(path: &Path) -> Result<T, RulesError> {
    let text = fs::read_to_string(path).map_err(|source| RulesError::File {
        path: path.to_owned(),
        source,
    })?;
    toml::from_str(&text).map_err(|source| RulesError::Shape {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::{RulesError, read_companies, read_measures, read_splits};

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
        let mut seen = BTreeSet::new();
        for exception in &measures.exceptions {
            let name = (exception.company.as_str(), exception.measure.as_str());
            assert!(known.contains(name.0), "unknown company: {name:?}");
            assert!(seen.insert(name), "two exceptions: {name:?}");
            assert!(!exception.reason.is_empty(), "no reason: {name:?}");
        }
        let addresses = measures
            .exceptions
            .iter()
            .map(|exception| &exception.filing)
            .chain(splits.iter().map(|split| &split.filing));
        for address in addresses {
            assert!(
                address.starts_with("https://www.sec.gov/Archives/edgar/data/"),
                "not a filing: {address}"
            );
        }
        for split in &splits {
            assert!(known.contains(split.company.as_str()), "{}", split.company);
        }
    }

    #[test]
    fn a_misspelled_key_is_an_error() {
        let text =
            "version = 1\n[[measure]]\nid = \"revenue\"\nstatment = \"income\"\nkind = \"flow\"\n";
        let result = with_file("shape", text, read_measures);
        assert!(matches!(result, Err(RulesError::Shape { .. })));
    }

    #[test]
    fn rules_that_contradict_each_other_are_an_error() {
        let text = "version = 1
[[measure]]
id = \"assets\"
statement = \"balance\"
kind = \"balance\"
formula = { plus = [\"debt\"] }
[[exception]]
company = \"acme\"
measure = \"cash\"
reason = \"test\"
filing = \"https://www.sec.gov/\"
";
        let Err(RulesError::Mistakes { mistakes, .. }) = with_file("mistakes", text, read_measures)
        else {
            panic!("the file has two mistakes");
        };
        assert_eq!(mistakes.len(), 2, "{mistakes:?}");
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
