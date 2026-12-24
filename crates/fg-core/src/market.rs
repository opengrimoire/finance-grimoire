//! What a company is worth on the stock market: the price of each class of shares times its number of shares.
//!
//! Prices are never adjusted for splits, and no day between two prices is filled. A number of shares comes from
//! the first page of a filing, and only the splits between that filing and the price change it.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::calculate::calculate;
use crate::fact::Fact;
use crate::figure::{Figure, Formula, Missing, Note};
use crate::period::Period;
use crate::split::Split;

/// Identifier of the result.
pub const MARKET_VALUE: &str = "market_value";
/// Tag of the number of shares on the first page of a filing.
const COVER_TAG: &str = "EntityCommonStockSharesOutstanding";
/// Axis that separates the classes of shares.
const CLASS_AXIS: &str = "us-gaap:StatementClassOfStockAxis";
/// Unit of a price.
const PRICE_UNIT: &str = "USD/shares";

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
    /// Name of the class in the first page of filings. A company with one class has none.
    pub member: Option<String>,
}

impl ShareClass {
    fn dimensions(&self) -> String {
        self.member
            .as_ref()
            .map_or_else(String::new, |member| format!("{CLASS_AXIS}={member}"))
    }
}

/// Where a price comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
pub enum PriceOrigin {
    /// A file of the SEC about shares that were not delivered. It gives the closing price of the day before.
    Fails {
        /// Address of the file.
        address: String,
        /// Date of the row.
        reported: Date,
    },
    /// Reports of funds to the SEC about what they own at the end of a quarter.
    Holdings {
        /// Address of the file.
        address: String,
        /// Number of reports. The price is the one in the middle.
        reports: u32,
    },
    /// The user typed it.
    Typed,
}

/// A closing price, as it was on its day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Price {
    /// Symbol at the exchange.
    pub ticker: String,
    /// Trading day.
    pub day: Date,
    /// Dollars for one share.
    pub value: Decimal,
    /// Where it comes from.
    pub origin: PriceOrigin,
}

impl Price {
    /// Shows the price with its day and its source.
    #[must_use]
    pub fn figure(&self) -> Figure {
        Figure::Price {
            value: self.value.normalize(),
            unit: PRICE_UNIT.to_owned(),
            period: moment(self.day),
            ticker: self.ticker.clone(),
            origin: self.origin.clone(),
        }
    }
}

/// The prices of all listed classes of a company on one day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    day: Date,
    prices: Vec<Price>,
}

impl Quote {
    /// Puts the prices of one day together. Returns none without prices or with prices of several days.
    #[must_use]
    pub fn new(prices: Vec<Price>) -> Option<Self> {
        let day = prices.first()?.day;
        prices
            .iter()
            .all(|price| price.day == day)
            .then_some(Self { day, prices })
    }

    /// Returns the trading day.
    #[must_use]
    pub fn day(&self) -> Date {
        self.day
    }

    /// Lists the prices, one for each listed class.
    #[must_use]
    pub fn prices(&self) -> &[Price] {
        &self.prices
    }
}

/// The shares and prices of one company.
#[derive(Debug)]
pub struct Market<'a> {
    classes: &'a [ShareClass],
    /// Numbers of shares on first pages, for each class.
    counts: Vec<Vec<&'a Fact>>,
    splits: Vec<&'a Split>,
    /// Days on which each listed class has a price.
    quotes: BTreeMap<Date, Quote>,
}

impl<'a> Market<'a> {
    /// Gathers the shares and prices of a company.
    #[must_use]
    pub fn new(
        splits: &'a [Split],
        company: &str,
        classes: &'a [ShareClass],
        facts: &'a [Fact],
        prices: &[Price],
    ) -> Self {
        let counts = classes
            .iter()
            .map(|class| {
                let dimensions = class.dimensions();
                facts
                    .iter()
                    .filter(|fact| fact.tag == COVER_TAG && fact.dimensions == dimensions)
                    .filter(|fact| fact.value.is_some())
                    .collect()
            })
            .collect();
        let tickers: BTreeSet<&str> = classes
            .iter()
            .filter_map(|class| class.ticker.as_deref())
            .collect();
        let mut days: BTreeMap<Date, BTreeMap<&str, &Price>> = BTreeMap::new();
        for price in prices {
            if tickers.contains(price.ticker.as_str()) {
                days.entry(price.day)
                    .or_default()
                    .insert(&price.ticker, price);
            }
        }
        let quotes = days
            .into_iter()
            .filter(|(_, prices)| prices.len() == tickers.len())
            .filter_map(|(day, prices)| {
                Some((day, Quote::new(prices.into_values().cloned().collect())?))
            })
            .collect();
        Self {
            classes,
            counts,
            splits: splits
                .iter()
                .filter(|split| split.company == company)
                .collect(),
            quotes,
        }
    }

    /// Returns the first prices on a day or after it.
    #[must_use]
    pub fn quote_since(&self, day: Date) -> Option<&Quote> {
        self.quotes.range(day..).next().map(|(_, quote)| quote)
    }

    /// Returns the newest prices.
    #[must_use]
    pub fn last_quote(&self) -> Option<&Quote> {
        self.quotes.values().next_back()
    }

    /// Returns what all shares are worth at the prices of a day, with the shares that were known on that day.
    #[must_use]
    pub fn value(&self, quote: &Quote) -> Figure {
        let period = moment(quote.day);
        let missing = |reason| Figure::Missing { period, reason };
        // An amended report can repeat an old first page, so the day of the count goes before the filing.
        let newest = self
            .counts
            .iter()
            .flatten()
            .filter(|fact| fact.filing.filed <= quote.day)
            .max_by_key(|fact| (fact.period_end, fact.filing.filed));
        let Some(newest) = newest else {
            return missing(Missing::NotReported);
        };
        let mut values = Vec::new();
        for (class, counts) in self.classes.iter().zip(&self.counts) {
            let count = counts
                .iter()
                .find(|fact| fact.filing.accession == newest.filing.accession);
            let price = self.price(class, quote);
            let (Some(count), Some(price)) = (count, price) else {
                return missing(Missing::Incomplete);
            };
            let Some(count) = Figure::reported(count, false, None) else {
                return missing(Missing::Incomplete);
            };
            let splits = self
                .splits
                .iter()
                .filter(|split| split.date > newest.filing.filed && split.date <= quote.day)
                .map(|split| split.figure());
            let inputs = [price.figure(), count].into_iter().chain(splits).collect();
            // The whole is the value of the company. A part of it is only the value of a class.
            let measure = (self.classes.len() == 1).then_some(MARKET_VALUE);
            let value = calculate(Formula::Product, inputs, period, measure);
            values.push(match &class.price_of {
                Some(listed) => value.with_note(Note::PriceOfClass {
                    class: class.class.clone(),
                    listed: listed.clone(),
                }),
                None => value,
            });
        }
        if values.len() == 1 {
            values.remove(0)
        } else {
            calculate(Formula::Sum, values, period, Some(MARKET_VALUE))
        }
    }

    /// Returns the price of a class, or the one of the listed class that stands for it.
    fn price<'q>(&self, class: &ShareClass, quote: &'q Quote) -> Option<&'q Price> {
        let listed = match &class.price_of {
            Some(name) => self.classes.iter().find(|other| other.class == *name)?,
            None => class,
        };
        let ticker = listed.ticker.as_ref()?;
        quote.prices.iter().find(|price| price.ticker == *ticker)
    }
}

/// Returns the end of a day as a period.
fn moment(day: Date) -> Period {
    Period {
        end: day,
        start: None,
    }
}

#[cfg(test)]
mod tests;
