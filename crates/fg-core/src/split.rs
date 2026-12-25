//! Share splits. Older filings give shares and prices per share as they were before a split.

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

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
    /// Shows the ratio, with the filing where it can be checked.
    #[must_use]
    pub fn figure(&self) -> Figure {
        Figure::Given {
            value: self.ratio.normalize(),
            unit: "ratio".to_owned(),
            period: Period {
                end: self.date,
                start: None,
            },
            origin: Given::Split,
            address: Some(self.filing.clone()),
        }
    }
}
