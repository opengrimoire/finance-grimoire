//! One company as the pipeline left it, with the rules that turn it into statements.

use std::path::Path;

use fg_core::calendar::Calendar;
use fg_core::fact::{Fact, Line};
use fg_core::market::Market;
use fg_core::measures::Measures;
use fg_core::split::Split;
use fg_core::standard::Standardizer;
use fg_data::rows::{RowError, read_facts, read_lines, read_prices};
use fg_data::rules::{RulesError, read_companies, read_measures, read_splits};
use thiserror::Error;

use crate::prepare::SourceFolder;

/// Why a company could not be read.
#[derive(Debug, Error)]
pub enum SourceError {
    /// The rules are not valid.
    #[error(transparent)]
    Rules(#[from] RulesError),
    /// The numbers cannot be read.
    #[error("{0}")]
    Rows(#[from] RowError),
    /// The company is not in the list.
    #[error("{0} is not in the list of companies")]
    Company(String),
}

/// The numbers of a company and the rules.
#[derive(Debug)]
pub struct Source {
    /// Short name of the company.
    pub company: String,
    /// The rules of the measures.
    pub measures: Measures,
    /// First fiscal year with all reports.
    pub first_fiscal_year: i16,
    /// The numbers of all filings.
    pub facts: Vec<Fact>,
    /// The lines of all statements.
    pub lines: Vec<Line>,
    /// Its shares and prices.
    pub market: Market,
    /// The splits of all companies.
    pub splits: Vec<Split>,
    /// When its fiscal year ends.
    pub calendar: Calendar,
}

impl Source {
    /// Reads one company of the pipeline and the rules in a folder.
    ///
    /// # Errors
    ///
    /// Fails if a file is missing or not valid, or if the company is unknown.
    pub fn read(rules: &Path, companies: &Path, id: &str) -> Result<Self, SourceError> {
        let list = read_companies(&rules.join("companies.toml"))?;
        let company = list
            .companies
            .into_iter()
            .find(|company| company.id == id)
            .ok_or_else(|| SourceError::Company(id.to_owned()))?;
        let folder = SourceFolder::new(companies, id);
        let splits = read_splits(&rules.join("splits.toml"))?;
        let facts = read_facts(&folder.facts())?;
        let prices = read_prices(&folder.prices())?;
        Ok(Self {
            market: Market::new(&splits, id, &company.shares, &facts, &prices),
            company: company.id,
            measures: read_measures(&rules.join("measures.toml"))?,
            first_fiscal_year: list.first_fiscal_year,
            facts,
            lines: read_lines(&folder.lines())?,
            splits,
            calendar: Calendar {
                year_end_month: company.fiscal_year_end_month,
            },
        })
    }

    /// Applies the rules.
    #[must_use]
    pub fn standardizer(&self) -> Standardizer<'_> {
        Standardizer::new(
            &self.measures,
            &self.splits,
            &self.company,
            self.calendar,
            &self.facts,
            &self.lines,
        )
    }
}
