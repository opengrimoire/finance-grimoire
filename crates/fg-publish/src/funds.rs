//! The price of a share at the end of a month, from what funds told the SEC that they hold (Form N-PORT).
//!
//! A fund reports how many shares it holds on the last day of a month, and what they are worth in US dollars. The
//! value divided by the number is a price. One fund can be wrong, and funds do not all use the same day. So a month
//! has a price only when most of its funds agree. The price is the one of the fund in the middle of those that
//! agree, so it is a number of one report that anyone can open.
//!
//! A fund takes the price at the exchange, in the currency of the exchange, and changes it to dollars with the
//! exchange rate of an hour that it chooses. Funds that agree at the exchange can so differ in dollars. So the
//! funds are compared in the currency of the holding when most of them give it. A price in dollars is then the one
//! of the fund in the middle of those that agree, by their prices in dollars.
//!
//! It is not a closing price of an exchange. Nothing is adjusted, and a month without enough funds has no price.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use fg_core::market::{DOLLARS, Price, PriceOrigin};
use fg_data::rows::FundHolding;
use jiff::civil::Date;
use rust_decimal::{Decimal, RoundingStrategy};

/// Unit of a balance that is a number of shares.
const NUMBER_OF_SHARES: &str = "NS";
/// Two prices agree if the higher one is at most this part above the lower one: 0.5%.
const AGREEMENT: Decimal = Decimal::from_parts(5, 0, 0, false, 3);
/// Fewest funds that must agree on a price.
const FEWEST_FUNDS: usize = 5;
/// Decimals of a price, as everywhere in the app.
const PRICE_DECIMALS: u32 = 8;
/// A larger change between two prices in a row can be a split that nobody wrote down, or a wrong price.
const LARGE_CHANGE: Decimal = Decimal::from_parts(4, 0, 0, false, 1);
/// A change of more than this that the next price takes back can be one wrong price.
const LARGE_REVERSAL: Decimal = Decimal::from_parts(15, 0, 0, false, 2);
/// Currencies whose unit is worth less than one US dollar. Only for them, the size of an exchange rate says its
/// direction.
const WORTH_LESS_THAN_A_DOLLAR: [&str; 1] = ["MXN"];
/// Where the SEC keeps each report.
const ARCHIVES: &str = "https://www.sec.gov/Archives/edgar/data";
/// The page of the SEC with the data sets of the reports. It stands for a report without an address.
const DATA_SETS: &str = "https://www.sec.gov/data-research/sec-markets-data/form-n-port-data-sets";
/// Digits of the number of a report: ten of who sent it, two of the year and six of the order.
const ACCESSION_DIGITS: [usize; 3] = [10, 2, 6];

/// Why a holding does not count for any price.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOut {
    /// The same holding of the same report is in two data sets.
    Repeated,
    /// The balance is not a number of shares.
    NotShares,
    /// The balance or the value is missing or is not a positive number, or they give no price.
    NoNumber,
    /// The fund sent a later report for the same day.
    Corrected,
    /// The same report has a larger holding of the share.
    SmallerHolding,
    /// Most funds of the month reported another day.
    AnotherDay,
    /// The fund gave no exchange rate to the currency in which the funds are compared.
    NoRate,
    /// The data set names neither the series nor the registrant of the report.
    NoFund,
}

impl LeftOut {
    /// Says the reason in words.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Repeated => "the same holding is in two data sets",
            Self::NotShares => "the balance is not a number of shares",
            Self::NoNumber => "the balance and the value give no price",
            Self::Corrected => "the fund sent a later report for the same day",
            Self::SmallerHolding => "the report has a larger holding of the share",
            Self::AnotherDay => "most funds of the month reported another day",
            Self::NoRate => {
                "the fund gave no exchange rate to the currency in which the funds are compared"
            }
            Self::NoFund => "the data set does not name the fund of the report",
        }
    }
}

/// Why a month has no price.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refusal {
    /// The currency of the statements on that day is not known.
    NoCurrency,
    /// Nothing says the direction of the exchange rates of the currency of the statements.
    RateDirection,
    /// Fewer funds than needed agree.
    FewFunds,
    /// The funds that agree are not more than half.
    NoAgreement,
}

impl Refusal {
    /// Says the reason in words.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::NoCurrency => "no filing says the currency of the statements on that day",
            Self::RateDirection => {
                "the direction of the exchange rates of the currency of the statements is not known"
            }
            Self::FewFunds => "too few funds agree",
            Self::NoAgreement => "the funds that agree are not more than half",
        }
    }
}

/// The price of one month.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthPrice {
    /// Day of the holdings, the last one of the month for most funds. It can be a day without trading.
    pub day: Date,
    /// Price of what the funds count as one share, which can be a unit of several shares.
    pub value: Decimal,
    /// Currency of the price.
    pub currency: String,
    /// Funds that agree. The price is the one of the fund in their middle.
    pub agreeing: u32,
    /// Funds with a price on that day.
    pub funds: u32,
    /// Currency in which the funds agree, if it is not the currency of the price.
    pub compared_in: Option<String>,
    /// The report of the fund in the middle.
    pub accession: String,
    /// Day on which the SEC got that report.
    pub filed: Date,
    /// Number at the SEC of the company that sent that report, if the data set has it.
    pub registrant_cik: Option<String>,
}

impl MonthPrice {
    /// Returns the address of the report with the price. A report without the number of who sent it has no
    /// address of its own, so the page of the data sets stands for it.
    #[must_use]
    pub fn address(&self) -> String {
        let sender = self
            .registrant_cik
            .as_deref()
            .and_then(|cik| cik.trim().parse::<u64>().ok());
        let parts: Vec<&str> = self.accession.split('-').collect();
        let is_number = parts.len() == ACCESSION_DIGITS.len()
            && parts.iter().zip(ACCESSION_DIGITS).all(|(part, digits)| {
                part.len() == digits && part.bytes().all(|byte| byte.is_ascii_digit())
            });
        match sender {
            Some(sender) if is_number => format!(
                "{ARCHIVES}/{sender}/{}/{}-index.htm",
                parts.concat(),
                self.accession
            ),
            _ => DATA_SETS.to_owned(),
        }
    }

    /// Returns the price as the app keeps it, for the symbol of the class.
    #[must_use]
    pub fn price(&self, ticker: &str) -> Price {
        Price {
            ticker: ticker.to_owned(),
            day: self.day,
            value: self.value,
            currency: self.currency.clone(),
            origin: PriceOrigin::Funds {
                address: self.address(),
                reported: self.filed,
                agreeing: self.agreeing,
                funds: self.funds,
                compared_in: self.compared_in.clone(),
            },
        }
    }
}

/// A month without a price.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoPrice {
    /// Day of the holdings that most funds of the month reported.
    pub day: Date,
    /// Why.
    pub refusal: Refusal,
    /// Most funds that agree.
    pub agreeing: u32,
    /// Funds with a price on that day, or all funds of that day if no price was calculated.
    pub funds: u32,
}

/// What the holdings of one share give.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonthPrices {
    /// One price for each month with enough funds that agree, from old to new.
    pub prices: Vec<MonthPrice>,
    /// The other months, from old to new.
    pub refused: Vec<NoPrice>,
    /// How many holdings count for no price, by reason.
    pub left_out: BTreeMap<LeftOut, usize>,
}

impl MonthPrices {
    /// Says what the holdings gave, one line for each thing that a maintainer must see: the months with a price,
    /// each month without one with its reason, the changes between prices to look at, and the holdings that count
    /// for no price.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(match (self.prices.first(), self.prices.last()) {
            (Some(first), Some(last)) => format!(
                "Prices that funds reported: {} months, from {} to {}",
                self.prices.len(),
                first.day,
                last.day
            ),
            _ => "Prices that funds reported: none".to_owned(),
        });
        let mut compared: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for price in &self.prices {
            if let Some(other) = &price.compared_in {
                *compared
                    .entry((price.currency.as_str(), other.as_str()))
                    .or_default() += 1;
            }
        }
        lines.extend(compared.iter().map(|((currency, other), months)| {
            format!("Prices in {currency} of funds that agree in {other}: {months} months")
        }));
        lines.extend(self.refused.iter().map(|month| {
            format!(
                "No price for {}: {} ({} of {} funds agree)",
                month.day,
                month.refusal.reason(),
                month.agreeing,
                month.funds
            )
        }));
        lines.extend(self.changes_to_look_at());
        lines.extend(
            self.left_out
                .iter()
                .map(|(why, holdings)| format!("Left out: {holdings} holdings, {}", why.reason())),
        );
        lines
    }

    /// Lists the changes between prices in a row that a maintainer must look at. A large change can be a split
    /// that nobody wrote down, or a wrong price. A change that the next price takes back can be one wrong price.
    /// No price is removed for such a change, because large falls are often real.
    fn changes_to_look_at(&self) -> Vec<String> {
        let changes: Vec<(&MonthPrice, &MonthPrice, Decimal)> = self
            .prices
            .windows(2)
            .filter_map(|pair| {
                let (old, new) = (&pair[0], &pair[1]);
                // Prices in two currencies say nothing about each other.
                if old.currency != new.currency {
                    return None;
                }
                let change = new
                    .value
                    .checked_div(old.value)?
                    .checked_sub(Decimal::ONE)?;
                Some((old, new, change))
            })
            .collect();
        let mut lines: Vec<String> = changes
            .iter()
            .filter(|(_, _, change)| change.abs() > LARGE_CHANGE)
            .map(|(old, new, change)| {
                format!(
                    "Look at the change of {} from {} on {} to {} on {}",
                    percent(*change),
                    old.value.normalize(),
                    old.day,
                    new.value.normalize(),
                    new.day
                )
            })
            .collect();
        for pair in changes.windows(2) {
            let ((_, middle, there), (next, _, back)) = (pair[0], pair[1]);
            let opposite = there.is_sign_negative() != back.is_sign_negative();
            if middle.day == next.day && opposite && there.abs().min(back.abs()) > LARGE_REVERSAL {
                lines.push(format!(
                    "Look at the change of {} and then {} at {} on {}",
                    percent(there),
                    percent(back),
                    middle.value.normalize(),
                    middle.day
                ));
            }
        }
        lines
    }
}

/// The fund of a report.
///
/// The data sets name the series of a fund. A registrant with only one fund has no series, so the registrant
/// stands for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fund<'a> {
    Series(&'a str),
    Registrant(&'a str),
}

impl<'a> Fund<'a> {
    /// Returns the fund of a holding, or nothing if its row names neither a series nor a registrant.
    ///
    /// A report never stands for a fund: a fund that corrects a report sends another one, and the two would
    /// count as two funds.
    fn of(holding: &'a FundHolding) -> Option<Self> {
        let named = |text: &'a Option<String>| {
            text.as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty())
        };
        named(&holding.series)
            .map(Self::Series)
            .or_else(|| named(&holding.registrant_cik).map(Self::Registrant))
    }
}

/// What one fund says about the share on one day.
#[derive(Clone, Debug)]
struct Observation<'a> {
    fund: Fund<'a>,
    accession: &'a str,
    filed: Date,
    reported: Date,
    holding: &'a str,
    registrant_cik: Option<&'a str>,
    balance: Decimal,
    /// Price of one share in US dollars.
    dollars: Decimal,
    currency: Option<&'a str>,
    rate: Option<Decimal>,
}

impl<'a> Observation<'a> {
    fn of(holding: &'a FundHolding, fund: Fund<'a>) -> Result<Self, LeftOut> {
        if holding.unit.as_deref() != Some(NUMBER_OF_SHARES) {
            return Err(LeftOut::NotShares);
        }
        let balance = positive(holding.balance.as_deref()).ok_or(LeftOut::NoNumber)?;
        let value = positive(holding.value.as_deref()).ok_or(LeftOut::NoNumber)?;
        let dollars = value.checked_div(balance).ok_or(LeftOut::NoNumber)?;
        Ok(Self {
            fund,
            accession: &holding.accession,
            filed: holding.filed,
            reported: holding.reported,
            holding: &holding.holding,
            registrant_cik: holding.registrant_cik.as_deref(),
            balance,
            dollars,
            currency: holding.currency.as_deref(),
            rate: positive(holding.exchange_rate.as_deref()),
        })
    }

    /// Returns the price of one share in US dollars or in a currency that is worth less than one dollar.
    ///
    /// A fund writes the exchange rate in one of two directions and does not say which one. A rate under 1 is
    /// read as dollars for one unit of the currency, and another rate as units of the currency for one dollar.
    /// This is wrong for a currency that is worth more than one dollar, so [`month_price`] refuses those.
    fn price_in(&self, currency: &str) -> Result<Decimal, LeftOut> {
        let price = if currency == DOLLARS {
            Some(self.dollars)
        } else {
            let rate = self
                .rate
                .filter(|_| self.currency == Some(currency))
                .ok_or(LeftOut::NoRate)?;
            if rate < Decimal::ONE {
                self.dollars.checked_div(rate)
            } else {
                self.dollars.checked_mul(rate)
            }
        };
        price
            .map(|price| {
                price.round_dp_with_strategy(PRICE_DECIMALS, RoundingStrategy::MidpointAwayFromZero)
            })
            .filter(|price| *price > Decimal::ZERO)
            .map(|price| price.normalize())
            .ok_or(LeftOut::NoNumber)
    }
}

/// Reads a positive number exactly as it is written.
fn positive(text: Option<&str>) -> Option<Decimal> {
    let number = Decimal::from_str_exact(text?.trim()).ok()?;
    (number > Decimal::ZERO).then_some(number)
}

/// Calculates the price of each month from the holdings of one share.
///
/// `currency_on` gives the currency of the statements of the company on a day. The prices have that currency, so
/// that they can be compared with the statements.
#[must_use]
pub fn month_prices<'c>(
    holdings: &[FundHolding],
    currency_on: impl Fn(Date) -> Option<&'c str>,
) -> MonthPrices {
    let mut left_out: BTreeMap<LeftOut, usize> = BTreeMap::new();
    let mut leave = |reason| *left_out.entry(reason).or_default() += 1;

    // A fund that corrects a report sends a new one for the same day. Only the newest one counts, also when
    // its holding gives no price.
    let mut newest: BTreeMap<(Fund<'_>, Date), (Date, &str)> = BTreeMap::new();
    for holding in holdings {
        let Some(fund) = Fund::of(holding) else {
            continue;
        };
        let report = (holding.filed, holding.accession.as_str());
        let known = newest.entry((fund, holding.reported)).or_insert(report);
        *known = report.max(*known);
    }

    let mut seen = BTreeSet::new();
    let mut observed = Vec::new();
    for holding in holdings {
        if !seen.insert((holding.accession.as_str(), holding.holding.as_str())) {
            leave(LeftOut::Repeated);
            continue;
        }
        let Some(fund) = Fund::of(holding) else {
            leave(LeftOut::NoFund);
            continue;
        };
        let report = (holding.filed, holding.accession.as_str());
        if newest.get(&(fund, holding.reported)) != Some(&report) {
            leave(LeftOut::Corrected);
            continue;
        }
        match Observation::of(holding, fund) {
            Ok(observation) => observed.push(observation),
            Err(reason) => leave(reason),
        }
    }

    // A report can have the share in several holdings. The largest one stands for the fund.
    let mut funds: BTreeMap<(Date, Fund<'_>), Observation<'_>> = BTreeMap::new();
    for one in observed {
        // Between equal holdings, the first one of the report counts.
        let is_largest = funds.get(&(one.reported, one.fund)).is_none_or(|other| {
            (one.balance, Reverse(one.holding)) > (other.balance, Reverse(other.holding))
        });
        if is_largest && funds.insert((one.reported, one.fund), one).is_none() {
            continue;
        }
        // This holding is smaller, or it took the place of a smaller one.
        leave(LeftOut::SmallerHolding);
    }

    let mut months: BTreeMap<(i16, i8), BTreeMap<Date, Vec<Observation<'_>>>> = BTreeMap::new();
    for ((day, _), one) in funds {
        let month = months.entry((day.year(), day.month())).or_default();
        month.entry(day).or_default().push(one);
    }

    let mut result = MonthPrices::default();
    for days in months.into_values() {
        // Funds do not all report the same day, for example when a month ends on a weekend.
        let most = days.iter().max_by_key(|(day, funds)| (funds.len(), **day));
        let Some((&day, _)) = most else {
            continue;
        };
        for (other, funds) in &days {
            if *other != day {
                funds.iter().for_each(|_| leave(LeftOut::AnotherDay));
                continue;
            }
            match month_price(day, funds, currency_on(day), &mut leave) {
                Ok(price) => result.prices.push(price),
                Err(refused) => result.refused.push(refused),
            }
        }
    }
    result.left_out = left_out;
    result
}

/// Calculates the price of a month from the funds of its day, each with one holding.
fn month_price(
    day: Date,
    funds: &[Observation<'_>],
    currency: Option<&str>,
    leave: &mut impl FnMut(LeftOut),
) -> Result<MonthPrice, NoPrice> {
    let refuse = |refusal, agreeing: usize, funds: usize| NoPrice {
        day,
        refusal,
        agreeing: count(agreeing),
        funds: count(funds),
    };
    let Some(currency) = currency else {
        return Err(refuse(Refusal::NoCurrency, 0, funds.len()));
    };
    if currency != DOLLARS && !WORTH_LESS_THAN_A_DOLLAR.contains(&currency) {
        return Err(refuse(Refusal::RateDirection, 0, funds.len()));
    }
    let compared = comparison_currency(funds, currency);
    // A fund that cannot be compared still has a price of the day. It counts among the funds, so that the funds
    // that agree are more than half of all of them.
    let of_the_day = funds
        .iter()
        .filter(|fund| fund.price_in(currency).is_ok())
        .count();
    // Each fund has a price to compare and a price in the currency of the statements. They are often the same.
    let mut priced = Vec::new();
    for fund in funds {
        let prices = fund
            .price_in(compared)
            .and_then(|price| Ok((price, (fund.price_in(currency)?, fund))));
        match prices {
            Ok(prices) => priced.push(prices),
            Err(reason) => leave(reason),
        }
    }
    priced.sort_unstable_by_key(|(price, (_, fund))| (*price, fund.fund, fund.accession));
    let group = largest_group(&priced);
    if group.len() < FEWEST_FUNDS {
        return Err(refuse(Refusal::FewFunds, group.len(), of_the_day));
    }
    // Without more than half of the funds, another group of funds could agree on another price.
    if group.len() * 2 <= of_the_day {
        return Err(refuse(Refusal::NoAgreement, group.len(), of_the_day));
    }
    let mut agreeing: Vec<_> = group.iter().map(|(_, own)| own).collect();
    agreeing.sort_unstable_by_key(|(value, fund)| (*value, fund.fund, fund.accession));
    // Between two funds in the middle, the lower one counts: the price is always the number of one report.
    let middle = agreeing.get(agreeing.len().saturating_sub(1) / 2);
    let Some((value, fund)) = middle else {
        return Err(refuse(Refusal::FewFunds, 0, of_the_day));
    };
    Ok(MonthPrice {
        day,
        value: *value,
        currency: currency.to_owned(),
        agreeing: count(group.len()),
        funds: count(of_the_day),
        compared_in: (compared != currency).then(|| compared.to_owned()),
        accession: fund.accession.to_owned(),
        filed: fund.filed,
        registrant_cik: fund.registrant_cik.map(str::to_owned),
    })
}

/// Chooses the currency in which the funds of a day are compared, for a price in `currency`.
///
/// Funds with a share of an exchange outside the United States agree on its price there. Their prices in dollars
/// differ more, because each fund chooses the hour of its exchange rate. So a price in dollars is compared in the
/// currency of the holding, when more than half of the funds name the same one with a rate that can be read. If
/// not, the funds are compared in the currency of the price.
fn comparison_currency<'a>(funds: &[Observation<'a>], currency: &'a str) -> &'a str {
    if currency != DOLLARS {
        return currency;
    }
    let mut named: BTreeMap<&str, usize> = BTreeMap::new();
    for fund in funds {
        let of_holding = fund
            .currency
            .filter(|code| fund.rate.is_some() && WORTH_LESS_THAN_A_DOLLAR.contains(code));
        if let Some(code) = of_holding {
            *named.entry(code).or_default() += 1;
        }
    }
    named
        .into_iter()
        .find(|(_, naming)| naming * 2 > funds.len())
        .map_or(currency, |(code, _)| code)
}

/// Returns the most funds in a row that agree on a price. `sorted` has the funds from the lowest price to the
/// highest one.
///
/// Between groups of the same size, the one with the closest prices wins, and then the one with the lowest prices.
fn largest_group<T>(sorted: &[(Decimal, T)]) -> &[(Decimal, T)] {
    let mut best: &[(Decimal, T)] = &[];
    let mut closest = Decimal::ZERO;
    for (start, (lowest, _)) in sorted.iter().enumerate() {
        let highest = lowest.saturating_mul(Decimal::ONE + AGREEMENT);
        let rest = sorted.get(start..).unwrap_or_default();
        let agreeing = rest.partition_point(|(price, _)| *price <= highest);
        let group = rest.get(..agreeing).unwrap_or_default();
        let spread = group
            .last()
            .map_or(Decimal::ZERO, |(price, _)| *price - *lowest);
        if group.len() > best.len() || (group.len() == best.len() && spread < closest) {
            best = group;
            closest = spread;
        }
    }
    best
}

/// Writes a change as whole percent with its sign.
fn percent(change: Decimal) -> String {
    let whole = (change * Decimal::ONE_HUNDRED).round();
    format!("{whole:+}%")
}
/// A number of funds never passes the limit of the column.
fn count(funds: usize) -> u32 {
    u32::try_from(funds).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
