//! Brings the files of a company from the extracted data of Scriptorium into the folder of all companies.
//!
//! Scriptorium collects and checks the reports of a source. It writes one folder for each company, with the
//! name that the source gives to the company. This step reads those files with the rules of this app, and it
//! copies them only if every row fits. The files stay as they are, so a later run of Scriptorium can replace
//! them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fg_core::fact::Source;
use fg_core::market::{Currencies, Price};
use fg_data::company::is_file_name;
use fg_data::rows::{RowError, read_facts, read_fund_holdings, read_lines, read_second_reading};
use fg_data::rules::{Company, RulesError, read_companies};
use parquet::errors::ParquetError;
use thiserror::Error;

use crate::funds::{MonthPrices, month_prices};
use crate::prepare::{PrepareError, SourceFolder, read, remove, write};
use crate::price_file::write_prices;

/// Why the files of a company did not come in.
#[derive(Debug, Error)]
pub enum ImportError {
    /// The rules cannot be read.
    #[error(transparent)]
    Rules(#[from] RulesError),
    /// The company is not in the rules.
    #[error("{0} is not in the list of companies")]
    Company(String),
    /// The rules give the company no folder of Scriptorium.
    #[error("{0} has no key at a source of Scriptorium")]
    NoKey(String),
    /// The key cannot be the name of a folder.
    #[error("{company}: the key {key} is not a plain name of a folder")]
    Key {
        /// The company.
        company: String,
        /// The key in the rules.
        key: String,
    },
    /// A file cannot be read or written, or the list of filings has another form.
    #[error("{company}: {source}")]
    File {
        /// The company.
        company: String,
        /// What happened.
        source: PrepareError,
    },
    /// A file of rows cannot be read.
    #[error("{company}: {path}: {source}")]
    Rows {
        /// The company.
        company: String,
        /// The file.
        path: PathBuf,
        /// What happened.
        source: RowError,
    },
    /// A filing does not belong to the source of its folder, or its identifier has another form.
    #[error("{company}: the filing {accession} does not have the form of its source")]
    Filing {
        /// The company.
        company: String,
        /// Identifier of the filing.
        accession: String,
    },
    /// A row names a filing that the list does not have.
    #[error("{company}: {} names the filing {accession}, which is not in the list of filings", file.display())]
    Unlisted {
        /// The company.
        company: String,
        /// The file with the row.
        file: PathBuf,
        /// Identifier of the filing.
        accession: String,
    },
    /// Funds report one share of the company, and the rules do not say which class it is.
    #[error("{0}: funds report one share, and the rules have several listed classes with prices")]
    Classes(String),
    /// The prices cannot be written as a file.
    #[error("{company}: the prices of funds cannot be written: {source}")]
    Prices {
        /// The company.
        company: String,
        /// What happened.
        source: ParquetError,
    },
}

/// What came in for one company.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    /// The company.
    pub company: String,
    /// Where its filings were published.
    pub source: Source,
    /// How many filings the list has.
    pub filings: usize,
    /// How many numbers and texts the filings have.
    pub facts: usize,
    /// How many lines the statements have.
    pub lines: usize,
    /// How many numbers of another reader came with it, if the rules name such a reader for the company.
    pub second_reading: Option<usize>,
    /// What the reports of funds give for the price of the share, if Scriptorium has such reports and the rules
    /// give the company a class with prices.
    pub prices: Option<MonthPrices>,
}

/// Brings the files of some companies. Without names, it brings every company that has a key at a source of
/// Scriptorium.
///
/// # Errors
///
/// Fails at the first company whose files do not fit. That company keeps the files that it had.
pub fn import(
    rules: &Path,
    extracted: &Path,
    companies: &Path,
    wanted: &[&str],
) -> Result<Vec<Imported>, ImportError> {
    let list = read_companies(&rules.join("companies.toml"))?.companies;
    let mut chosen = Vec::new();
    for name in wanted {
        let company = list
            .iter()
            .find(|company| company.id == *name)
            .ok_or_else(|| ImportError::Company((*name).to_owned()))?;
        if key_of(company).is_none() {
            return Err(ImportError::NoKey(company.id.clone()));
        }
        chosen.push(company);
    }
    if wanted.is_empty() {
        chosen.extend(list.iter().filter(|company| key_of(company).is_some()));
    }
    chosen
        .into_iter()
        .map(|company| import_one(extracted, companies, company))
        .collect()
}

/// Returns the first source of Scriptorium that has the company, with the key of the company there.
fn key_of(company: &Company) -> Option<(Source, &str)> {
    Source::ALL
        .into_iter()
        .find_map(|source| Some((source, company.key_at(source)?)))
}

fn import_one(
    extracted: &Path,
    companies: &Path,
    company: &Company,
) -> Result<Imported, ImportError> {
    let id = company.id.clone();
    let (source, key) = key_of(company).ok_or_else(|| ImportError::NoKey(id.clone()))?;
    if !is_file_name(key) {
        return Err(ImportError::Key {
            company: id,
            key: key.to_owned(),
        });
    }
    let to = SourceFolder::new(companies, &company.id);
    let folder = SourceFolder::new(&extracted.join(source.name()), key);
    let file = |source| ImportError::File {
        company: id.clone(),
        source,
    };
    let rows = |path: PathBuf| {
        let company = id.clone();
        move |source| ImportError::Rows {
            company,
            path,
            source,
        }
    };
    let filings = folder.filings().map_err(file)?;
    let mut listed = BTreeSet::new();
    for entry in &filings {
        let filing = &entry.filing;
        if filing.source != source || !filing.is_named_by_its_source() {
            return Err(ImportError::Filing {
                company: id,
                accession: filing.accession.clone(),
            });
        }
        listed.insert(filing.accession.as_str());
    }
    let facts = read_facts(&folder.facts()).map_err(rows(folder.facts()))?;
    let lines = read_lines(&folder.lines()).map_err(rows(folder.lines()))?;
    let named = facts
        .iter()
        .map(|fact| (folder.facts(), &fact.filing))
        .chain(lines.iter().map(|line| (folder.lines(), &line.filing)));
    for (path, key) in named {
        if key.source != source || !listed.contains(key.accession.as_str()) {
            return Err(ImportError::Unlisted {
                company: id,
                file: path,
                accession: key.accession.clone(),
            });
        }
    }
    let mut copies = vec![
        (folder.facts(), to.facts()),
        (folder.lines(), to.lines()),
        (folder.list(), to.list()),
    ];
    let reading = folder.second_reading();
    let has_reading = company.annual_reading.is_some()
        && reading.try_exists().map_err(|source| {
            file(PrepareError::File {
                path: reading.clone(),
                source,
            })
        })?;
    let second_reading = if has_reading {
        let numbers = read_second_reading(&reading).map_err(rows(reading.clone()))?;
        copies.push((reading, to.second_reading()));
        Some(numbers.len())
    } else {
        None
    };
    let reports = folder.fund_holdings();
    let has_reports = reports.try_exists().map_err(|source| {
        file(PrepareError::File {
            path: reports.clone(),
            source,
        })
    })?;
    // Scriptorium removes the reports of a company whose share was wrong in its list. The prices of an earlier
    // run are then of the wrong share, so they do not stay.
    let kept = to.prices();
    let had_prices = kept.try_exists().map_err(|source| {
        file(PrepareError::File {
            path: kept.clone(),
            source,
        })
    })?;
    let mut priced = company
        .shares
        .iter()
        .filter(|class| class.prices)
        .filter_map(|class| class.ticker.as_deref());
    let prices = match (priced.next(), priced.next()) {
        (Some(ticker), None) if has_reports || had_prices => {
            let holdings = if has_reports {
                read_fund_holdings(&reports).map_err(rows(reports.clone()))?
            } else {
                Vec::new()
            };
            let currencies = Currencies::of(&facts);
            let found = month_prices(&holdings, |day| currencies.on(day));
            let prices: Vec<Price> = found.prices.iter().map(|one| one.price(ticker)).collect();
            let content = write_prices(&prices).map_err(|source| ImportError::Prices {
                company: id.clone(),
                source,
            })?;
            Some((found, content))
        }
        (Some(_), Some(_)) if has_reports => return Err(ImportError::Classes(id)),
        _ => None,
    };
    let contents = copies
        .iter()
        .map(|(from, _)| read(from).map_err(file))
        .collect::<Result<Vec<_>, ImportError>>()?;
    for ((_, path), content) in copies.iter().zip(contents) {
        write(path, &content).map_err(file)?;
    }
    // A second reading of an earlier run does not stay when Scriptorium has none now, or when the rules no longer
    // name one. A comparison with it would pass for a check of the numbers of today.
    if !has_reading {
        remove(&to.second_reading()).map_err(file)?;
    }
    // The prices replace the ones of an earlier run, also when no month has a price now.
    let prices = match prices {
        Some((found, content)) => {
            write(&kept, &content).map_err(file)?;
            Some(found)
        }
        None => None,
    };
    Ok(Imported {
        company: id,
        source,
        filings: filings.len(),
        facts: facts.len(),
        lines: lines.len(),
        second_reading,
        prices,
    })
}
