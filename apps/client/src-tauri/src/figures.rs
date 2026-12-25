//! Many numbers at once with everything that explains them, for the files that the app writes.

use std::collections::HashMap;
use std::sync::Arc;

use fg_core::figure::Figure;
use fg_data::index::{Index, NumberKey, OutlookFigures};
use fg_data::user::UserData;
use fg_updates::downloads::Downloads;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::commands::{CommandError, answered};

/// Fields of a figure that hold other figures.
const NESTED: [&str; 2] = ["inputs", "versions"];

/// Figures that share their inputs. Most numbers of a company are an input of many others, so the interface gets
/// each one once.
#[derive(Debug, Default, Serialize)]
pub struct Several {
    /// Every different figure. Instead of its inputs and its versions it has their positions in this list. They
    /// always stand before it.
    figures: Vec<Value>,
    /// The positions of the figures that the interface asked for, in the same order.
    wanted: Vec<usize>,
    /// The position of each figure by its text.
    #[serde(skip)]
    places: HashMap<String, usize>,
}

impl Several {
    /// Collects figures in their order.
    ///
    /// # Errors
    ///
    /// Fails if a figure cannot be written as JSON.
    pub fn of<'a>(
        figures: impl IntoIterator<Item = &'a Figure>,
    ) -> Result<Self, serde_json::Error> {
        let mut several = Self::default();
        for figure in figures {
            let place = several.add(serde_json::to_value(figure)?);
            several.wanted.push(place);
        }
        Ok(several)
    }

    fn add(&mut self, mut figure: Value) -> usize {
        for name in NESTED {
            if let Some(Value::Array(others)) = figure.get_mut(name) {
                for other in others {
                    *other = self.add(other.take()).into();
                }
            }
        }
        let text = figure.to_string();
        *self.places.entry(text).or_insert_with(|| {
            self.figures.push(figure);
            self.figures.len() - 1
        })
    }
}

/// Every key comes from a table of the interface, so a key without a figure is a mistake and not a gap.
pub fn all_found(
    figures: Vec<Option<Figure>>,
    name: impl Fn(usize) -> String,
) -> Result<Several, CommandError> {
    let lost = figures.iter().position(Option::is_none);
    if let Some(place) = lost {
        let name = name(place);
        return Err(CommandError::Unreadable(format!("no answer for {name}")));
    }
    Several::of(figures.iter().flatten())
        .map_err(|error| CommandError::Unreadable(error.to_string()))
}

/// Returns numbers of the statements and ratios with everything that they were calculated from.
#[tauri::command]
pub async fn figures(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
    keys: Vec<NumberKey>,
) -> Result<Several, CommandError> {
    let answer = index.figures(&downloads.rules(), &company, &keys).await;
    let figures = answered(&downloads, answer).await?;
    all_found(figures, |place| format!("{:?}", keys[place]))
}

/// Returns ratios of the newest 12 months with the price of now.
#[tauri::command]
pub async fn figures_now(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    data: State<'_, UserData>,
    company: String,
    measures: Vec<String>,
) -> Result<Several, CommandError> {
    let typed = data.typed_quote(&company).await?;
    let answer = index
        .figures_now(&downloads.rules(), &company, &measures, typed)
        .await;
    let figures = answered(&downloads, answer).await?;
    all_found(figures, |place| measures[place].clone())
}

/// Returns every number of the forecast: first the next quarters, then the forecast and the real number of each
/// test in the past.
#[tauri::command]
pub async fn outlook_figures(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
) -> Result<Several, CommandError> {
    let answer = index.outlook_figures(&downloads.rules(), &company).await;
    let found = answered(&downloads, answer).await?;
    let found = found.ok_or_else(|| CommandError::Unreadable("no forecast".to_owned()))?;
    in_order(&found).map_err(|error| CommandError::Unreadable(error.to_string()))
}

/// Puts the numbers of a forecast in one line.
pub fn in_order(found: &OutlookFigures) -> Result<Several, serde_json::Error> {
    let tests = found.tests.iter();
    let tests = tests.flat_map(|test| [&test.forecast, &test.actual]);
    Several::of(found.ahead.iter().chain(tests))
}

#[cfg(test)]
mod tests {
    use fg_core::figure::{Cause, Missing};
    use fg_core::period::Period;
    use jiff::civil::date;
    use serde_json::json;

    use super::*;

    fn figure(day: i8, inputs: Vec<Figure>) -> Figure {
        let period = Period {
            start: None,
            end: date(2026, 1, day),
        };
        if inputs.is_empty() {
            return Figure::Missing {
                period,
                reason: Missing::NotReported,
            };
        }
        Figure::NoResult {
            period,
            cause: Cause::Missing {
                reason: Missing::NotReported,
            },
            formula: None,
            measure: None,
            inputs,
        }
    }

    #[test]
    fn a_shared_input_comes_once_and_before_its_result() {
        let (first, second) = (figure(1, vec![]), figure(2, vec![]));
        let sum = figure(3, vec![first.clone(), second.clone()]);
        let total = figure(4, vec![sum.clone(), first.clone()]);
        let several = Several::of([&total, &first, &sum, &total]).unwrap();
        assert_eq!(several.figures.len(), 4);
        assert_eq!(several.wanted, [3, 0, 2, 3]);
        assert_eq!(several.figures[2]["inputs"], json!([0, 1]));
        assert_eq!(several.figures[3]["inputs"], json!([2, 0]));
        let answer = serde_json::to_value(&several).unwrap();
        assert_eq!(answer.as_object().unwrap().len(), 2);
    }

    #[test]
    fn a_key_without_a_figure_is_an_error() {
        let name = |place: usize| format!("number {place}");
        let error = all_found(vec![Some(figure(1, vec![])), None], name).unwrap_err();
        assert!(error.to_string().ends_with("no answer for number 1"));
    }
}
