//! What a company is worth on the stock market: the price of each class of shares times its number of shares.
//!
//! Prices are never adjusted for splits, and no day between two prices is filled. A number of shares comes from
//! a filing, and only the splits between that filing and the price change it. A class that is traded as a unit of
//! several shares has the price of one unit, so its shares are counted as units.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::calculate::{PER_SHARE, PER_UNIT, calculate, is_currency};
use crate::fact::{Fact, Source};
use crate::figure::{Figure, Formula, Given, Missing, Note};
use crate::period::Period;
use crate::split::Split;

/// Identifier of the result.
pub const MARKET_VALUE: &str = "market_value";
/// Tag of the number of shares on the first page of a filing.
const COVER_TAG: &str = "EntityCommonStockSharesOutstanding";
/// Axis that separates the classes of shares.
const CLASS_AXIS: &str = "us-gaap:StatementClassOfStockAxis";
/// Tag of the number of shares in the notes of a report of Mexico. It counts all series together.
const NOTE_TAG: &str = "NumeroDeAccionesEnCirculacion";
/// Currency of the prices of the SEC.
pub const DOLLARS: &str = "USD";
/// Unit of a number without one, such as the shares in one unit of trade.
const RATIO: &str = "ratio";
/// Decimals of a price, as in the files of the SEC and in every calculation.
const PRICE_DECIMALS: u32 = 8;
/// A typed price above this is a mistake. It also keeps every product small enough to be exact.
const HIGHEST_PRICE: Decimal = Decimal::from_parts(100_000_000, 0, 0, false, 0);

/// Most days from a report to the price that counts for it. A later price says little about the report.
const LONGEST_WAIT: i32 = 31;

/// A class of common stock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareClass {
    /// For example `A`, or `common` if there is only one.
    pub class: String,
    /// Symbol at the exchange, if the class is listed.
    pub ticker: Option<String>,
    /// Whether the app has prices of this class.
    #[serde(default = "with_prices")]
    pub prices: bool,
    /// Shares in one unit of trade. Some shares are only traded as a unit of several ones, and a price is then
    /// for one unit.
    #[serde(default = "one_share")]
    pub shares_per_unit: NonZeroU32,
    /// Listed class whose price it uses.
    pub price_of: Option<String>,
    /// Name of the class in the first page of filings. A company with one class has none.
    pub member: Option<String>,
}

/// A class has prices unless the rules say that it has none.
const fn with_prices() -> bool {
    true
}

/// A class is traded share by share unless the rules say that a unit has several.
const fn one_share() -> NonZeroU32 {
    NonZeroU32::MIN
}

impl ShareClass {
    /// Shows how many shares one unit of trade has, if it has more than one. The rules of the app give the
    /// number, so it has no page.
    fn unit(&self, period: Period) -> Option<Figure> {
        (self.shares_per_unit > NonZeroU32::MIN).then(|| Figure::Given {
            value: Decimal::from(self.shares_per_unit.get()),
            unit: RATIO.to_owned(),
            period,
            origin: Given::SharesPerUnit,
            address: None,
        })
    }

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
        /// Last day of the quarter. It can be after the trading day.
        reported: Date,
        /// Number of reports. The price is the one in the middle.
        reports: u32,
    },
    /// Reports of funds to the SEC about what they hold at the end of a month (Form N-PORT). A month has a price
    /// only if most of its funds agree. The price is the one of the fund in the middle of those that agree. It is
    /// not a closing price of an exchange.
    Funds {
        /// Address of the report of the fund in the middle, or of the data sets if the report has no address.
        address: String,
        /// Day on which the SEC got that report.
        reported: Date,
        /// Funds that agree on the price.
        agreeing: u32,
        /// Funds with a price on that day.
        funds: u32,
        /// Currency in which the funds agree, if it is not the currency of the price. A fund changes the price at
        /// the exchange to US dollars with the exchange rate of an hour that it chooses. So funds that agree on
        /// the price at the exchange can differ in dollars.
        compared_in: Option<String>,
    },
    /// The user typed it.
    Typed,
}

/// The price of a share or of a unit of shares, as it was on its day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Price {
    /// Symbol at the exchange.
    pub ticker: String,
    /// Trading day, or the last day of a month for a price that funds reported.
    pub day: Date,
    /// Amount for one share, or for one unit of trade of the class.
    pub value: Decimal,
    /// Currency of the amount, for example `USD`.
    pub currency: String,
    /// Where it comes from.
    pub origin: PriceOrigin,
}

impl Price {
    /// Shows the price with its day and its source. `each` is the end of its unit: [`PER_SHARE`] or [`PER_UNIT`].
    fn figure(&self, each: &str) -> Figure {
        Figure::Price {
            value: self.value.normalize(),
            unit: format!("{}{each}", self.currency),
            period: moment(self.day),
            ticker: self.ticker.clone(),
            origin: self.origin.clone(),
        }
    }
}

/// The prices of all listed classes of a company on one day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

/// Why a typed price is not accepted. The interface checks the same before it asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TypedPriceError {
    /// Each listed share needs one price, and no other share.
    #[error("each listed share needs one price")]
    Shares,
    /// The value is not a positive number that can be stored exactly.
    #[error("a price is a positive number with at most {PRICE_DECIMALS} decimals")]
    Value,
    /// The SEC has a price of that day or of a later one.
    #[error("the day must be after the newest price of the SEC")]
    Old,
    /// The day did not come yet.
    #[error("the day is in the future")]
    Future,
}

/// What a company is worth now, with the prices that it uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Worth {
    /// Symbols of the listed classes, in the order of the rules.
    pub tickers: Vec<String>,
    /// Day of the newest prices of the SEC. A typed price must be of a later one.
    pub sec_day: Option<Date>,
    /// The prices, one for each symbol. Without any price it is empty.
    pub prices: Vec<Figure>,
    /// Shares in one unit of trade of each symbol, in the order of `tickers`. It is 1 for a class that trades
    /// share by share. A price is for one unit.
    pub shares_per_unit: Vec<NonZeroU32>,
    /// Currency of a price that the user types.
    pub currency: String,
    /// Value of all shares, if there is a price.
    pub value: Option<Figure>,
}

/// The numbers of shares that a filing gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Cover {
    /// Where the filing was published.
    source: Source,
    filed: Date,
    /// Day of the count.
    day: Date,
    /// One for each class, in the order of the classes. The filing can leave one out.
    counts: Vec<Option<Figure>>,
}

impl Cover {
    /// Tells whether another first page has the same numbers of shares.
    fn has_counts_of(&self, other: &Self) -> bool {
        let numbers = |cover: &Self| -> Vec<Option<Decimal>> {
            let counts = cover.counts.iter();
            counts
                .map(|count| Some(count.as_ref()?.number()?.0))
                .collect()
        };
        numbers(self) == numbers(other)
    }
}

/// Tells whether a text is the code of a currency, such as `USD`.
#[must_use]
pub fn is_currency_code(text: &str) -> bool {
    is_currency(text)
}

/// Tells whether a value can be the price of a share.
fn is_price(value: Decimal) -> bool {
    value > Decimal::ZERO && value <= HIGHEST_PRICE && value.normalize().scale() <= PRICE_DECIMALS
}

/// The currency of the statements of a company, from filing to filing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Currencies {
    /// The day of each filing that has amounts of money, with its currency, from old to new.
    filings: Vec<(Date, String)>,
}

impl Currencies {
    /// Reads the currency of each filing: the one that most of its amounts have.
    #[must_use]
    pub fn of(facts: &[Fact]) -> Self {
        let mut amounts: BTreeMap<(Date, &str), BTreeMap<&str, usize>> = BTreeMap::new();
        for fact in facts {
            let unit = fact.unit.as_deref().filter(|unit| is_currency(unit));
            let (Some(unit), Some(_)) = (unit, fact.value) else {
                continue;
            };
            let filing = (fact.filing.filed, fact.filing.accession.as_str());
            *amounts.entry(filing).or_default().entry(unit).or_default() += 1;
        }
        let filings = amounts
            .into_iter()
            .filter_map(|((filed, _), units)| {
                let units = units.into_iter();
                let (unit, _) = units.max_by_key(|(unit, amounts)| (*amounts, Reverse(*unit)))?;
                Some((filed, unit.to_owned()))
            })
            .collect();
        Self { filings }
    }

    /// Returns the currency of the newest filing that was public on a day.
    #[must_use]
    pub fn on(&self, day: Date) -> Option<&str> {
        let known = self.filings.iter().rev();
        let (_, currency) = known.into_iter().find(|(filed, _)| *filed <= day)?;
        Some(currency)
    }

    /// Returns the currency of the newest filing.
    #[must_use]
    pub fn newest(&self) -> Option<&str> {
        self.filings.last().map(|(_, currency)| currency.as_str())
    }
}

/// The shares and prices of one company. It has everything that a value needs, so it can be stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Market {
    classes: Vec<ShareClass>,
    covers: Vec<Cover>,
    splits: Vec<Split>,
    /// Days on which each listed class has a price.
    quotes: BTreeMap<Date, Quote>,
    currencies: Currencies,
}

impl Market {
    /// Gathers the shares and prices of a company.
    #[must_use]
    pub fn new(
        splits: &[Split],
        company: &str,
        classes: &[ShareClass],
        facts: &[Fact],
        prices: &[Price],
    ) -> Self {
        let tickers = tickers(classes);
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
            currencies: Currencies::of(facts),
            covers: covers(classes, facts),
            splits: splits
                .iter()
                .filter(|split| split.company == company)
                .cloned()
                .collect(),
            classes: classes.to_vec(),
            quotes,
        }
    }

    /// Names the listed classes that have prices with their symbols, in the order of the rules.
    pub fn listed(&self) -> impl Iterator<Item = (&str, &str)> {
        self.classes
            .iter()
            .filter(|one| one.prices)
            .filter_map(|one| Some((one.class.as_str(), one.ticker.as_deref()?)))
    }

    /// Makes the prices of one day from what the user typed for each symbol.
    ///
    /// # Errors
    ///
    /// Fails if a share, a value or the day is not right.
    pub fn typed(
        &self,
        day: Date,
        values: &BTreeMap<String, Decimal>,
        today: Date,
    ) -> Result<Quote, TypedPriceError> {
        let given: BTreeSet<&str> = values.keys().map(String::as_str).collect();
        if given != tickers(&self.classes) {
            return Err(TypedPriceError::Shares);
        }
        if !values.values().copied().all(is_price) {
            return Err(TypedPriceError::Value);
        }
        if self.last_quote().is_some_and(|last| day <= last.day) {
            return Err(TypedPriceError::Old);
        }
        if day > today {
            return Err(TypedPriceError::Future);
        }
        let prices = values.iter().map(|(ticker, value)| Price {
            ticker: ticker.clone(),
            day,
            value: value.normalize(),
            currency: self.typed_currency().to_owned(),
            origin: PriceOrigin::Typed,
        });
        Quote::new(prices.collect()).ok_or(TypedPriceError::Shares)
    }

    /// Returns the currency of a price that the user types: the one of the newest statements, so that the value
    /// of the shares can be compared with them. Without statements it is the dollar.
    #[must_use]
    pub fn typed_currency(&self) -> &str {
        self.currencies.newest().unwrap_or(DOLLARS)
    }

    /// Returns the prices that count now: the ones that the user typed if they are of a later day than the
    /// newest ones of the SEC, and those otherwise.
    ///
    /// Typed prices only count if every listed class has one that [`Self::typed`] accepts. They can come from
    /// another version of the app.
    #[must_use]
    pub fn current(&self, typed: Option<Quote>) -> Option<Quote> {
        let last = self.last_quote();
        typed
            .filter(|typed| last.is_none_or(|last| typed.day > last.day))
            .filter(|typed| {
                let priced: BTreeSet<&str> =
                    typed.prices.iter().map(|one| one.ticker.as_str()).collect();
                priced == tickers(&self.classes)
                    && typed
                        .prices
                        .iter()
                        .all(|one| is_price(one.value) && one.currency == self.typed_currency())
            })
            .or_else(|| last.cloned())
    }

    /// Returns what the company is worth now. See [`Self::current`] for the typed prices.
    #[must_use]
    pub fn worth(&self, typed: Option<Quote>) -> Worth {
        let quote = self.current(typed);
        let tickers: Vec<String> = self.listed().map(|(_, ticker)| ticker.to_owned()).collect();
        let shares_per_unit = self
            .classes
            .iter()
            .filter(|one| one.prices && one.ticker.is_some())
            .map(|one| one.shares_per_unit)
            .collect();
        let prices = tickers.iter().filter_map(|ticker| {
            let prices = &quote.as_ref()?.prices;
            prices.iter().find(|price| price.ticker == *ticker)
        });
        Worth {
            sec_day: self.last_quote().map(Quote::day),
            currency: self.typed_currency().to_owned(),
            shares_per_unit,
            prices: prices.map(|price| self.price_figure(price)).collect(),
            value: quote.as_ref().map(|quote| self.value(quote)),
            tickers,
        }
    }

    /// Returns the first prices on a day or after it, if they came within a month.
    #[must_use]
    pub fn quote_since(&self, day: Date) -> Option<&Quote> {
        let (_, quote) = self.quotes.range(day..).next()?;
        ((quote.day - day).get_days() <= LONGEST_WAIT).then_some(quote)
    }

    /// Lists the prices of every day, from old to new.
    pub fn quotes(&self) -> impl Iterator<Item = &Quote> {
        self.quotes.values()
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
            .covers
            .iter()
            .filter(|cover| cover.filed <= quote.day)
            .max_by_key(|cover| (cover.day, cover.filed));
        let Some(newest) = newest else {
            return missing(Missing::NotReported);
        };
        // The splits count from the first filing with this count, because an amendment repeats it as it was.
        let since = self
            .covers
            .iter()
            .filter(|cover| cover.day == newest.day && cover.has_counts_of(newest))
            .map(|cover| cover.filed)
            .min()
            .unwrap_or(newest.filed);
        let mut values = Vec::new();
        for (class, count) in self.classes.iter().zip(&newest.counts) {
            let price = self.price(class, quote);
            let (Some(count), Some(price)) = (count, price) else {
                return missing(Missing::Incomplete);
            };
            let splits = self
                .splits
                .iter()
                .filter(|split| split.date > since && split.date <= quote.day)
                .map(|split| split.figure(newest.source));
            // A price is for one unit of trade, so the shares count as units.
            let count = match class.unit(period) {
                Some(unit) => calculate(Formula::Quotient, vec![count.clone(), unit], period, None),
                None => count.clone(),
            };
            let inputs = [self.price_figure(price), count]
                .into_iter()
                .chain(splits)
                .collect();
            if self.classes.len() == 1 {
                return calculate(Formula::Product, inputs, period, Some(MARKET_VALUE));
            }
            // The part of a class is not the value of the company, so it only has the name of the class.
            let part = calculate(Formula::Product, inputs, period, None);
            values.push(part.with_note(Note::OfClass {
                class: class.class.clone(),
                listed: class.price_of.clone(),
            }));
        }
        if values.is_empty() {
            missing(Missing::NotReported)
        } else {
            calculate(Formula::Sum, values, period, Some(MARKET_VALUE))
        }
    }

    /// Shows a price with its day and its source. The price of a class that trades in units of several shares is
    /// for one unit. A class without a symbol that uses such a price gets no value, because the price says nothing
    /// about one share.
    fn price_figure(&self, price: &Price) -> Figure {
        let in_units = self.classes.iter().any(|class| {
            class.ticker.as_deref() == Some(price.ticker.as_str())
                && class.shares_per_unit > NonZeroU32::MIN
        });
        price.figure(if in_units { PER_UNIT } else { PER_SHARE })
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

/// Returns the symbols of the listed classes that have prices.
fn tickers(classes: &[ShareClass]) -> BTreeSet<&str> {
    classes
        .iter()
        .filter(|class| class.prices)
        .filter_map(|class| class.ticker.as_deref())
        .collect()
}

/// Returns the tag of the number of shares in the filings of a source.
const fn count_tag(source: Source) -> &'static str {
    match source {
        Source::Sec => COVER_TAG,
        Source::Cnbv => NOTE_TAG,
    }
}

/// Reads the numbers of shares of all filings. A filing can also give the number of an earlier day, and only
/// its newest one counts.
fn covers(classes: &[ShareClass], facts: &[Fact]) -> Vec<Cover> {
    let mut covers: BTreeMap<&str, Cover> = BTreeMap::new();
    for (place, class) in classes.iter().enumerate() {
        let dimensions = class.dimensions();
        for fact in facts {
            if fact.tag != count_tag(fact.filing.source) || fact.dimensions != dimensions {
                continue;
            }
            let Some(count) = Figure::reported(fact, false, None) else {
                continue;
            };
            let cover = covers
                .entry(&fact.filing.accession)
                .or_insert_with(|| Cover {
                    source: fact.filing.source,
                    filed: fact.filing.filed,
                    day: fact.period_end,
                    counts: vec![None; classes.len()],
                });
            cover.day = cover.day.max(fact.period_end);
            let known = &mut cover.counts[place];
            if known
                .as_ref()
                .is_none_or(|known| known.period().end < fact.period_end)
            {
                *known = Some(count);
            }
        }
    }
    covers.into_values().collect()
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
