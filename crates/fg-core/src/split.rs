//! Share splits. Older filings give shares and prices per share as they were before a split.

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::fact::Source;
use crate::figure::{Figure, Given};
use crate::period::Period;

/// One split of the shares of a company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    /// Identifier of the company.
    pub company: String,
    /// First day of trading after the split. Filings from this day on use the new shares.
    pub date: Date,
    /// New shares for each old share.
    pub ratio: Decimal,
    /// Address of a filing that shows it.
    pub filing: String,
}

impl Split {
    /// Shows the ratio, with the filing where it can be checked. The rules name a report of the source of the
    /// company, so the ratio has an address only if that source opens its documents.
    #[must_use]
    pub fn figure(&self, source: Source) -> Figure {
        Figure::Given {
            value: self.ratio.normalize(),
            unit: "ratio".to_owned(),
            period: Period {
                end: self.date,
                start: None,
            },
            origin: Given::Split,
            address: source.opens().then(|| self.filing.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn the_ratio_has_an_address_only_if_the_source_opens_its_documents() {
        let split = Split {
            company: "acme".to_owned(),
            date: date(2020, 8, 31),
            ratio: Decimal::from(4),
            filing: "https://www.sec.gov/".to_owned(),
        };
        let address = |source| match split.figure(source) {
            Figure::Given { address, .. } => address,
            other => panic!("a ratio is given: {other:?}"),
        };
        assert_eq!(address(Source::Sec), Some(split.filing.clone()));
        assert_eq!(address(Source::Cnbv), None);
    }
}
