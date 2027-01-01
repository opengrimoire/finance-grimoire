//! Compares the rows of the pipeline with what the app reads from the same files.

use std::path::PathBuf;

use fg_core::fact::{Fact, FilingKey, Line, Statement};
use fg_core::market::{Price, PriceOrigin};
use fg_data::rows::{RowError, read_facts, read_lines, read_prices};
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../pipeline/tests/fixtures/rows")
        .join(name)
}

fn expected(name: &str) -> Value {
    let text = std::fs::read_to_string(fixture(name)).expect("the fixture exists");
    serde_json::from_str(&text).expect("the fixture is JSON")
}

fn joined(filing: &FilingKey, rest: Value) -> Value {
    let mut row = json!({
        "cik": filing.cik,
        "accession": filing.accession,
        "form": filing.form,
        "filed": filing.filed.to_string(),
    });
    if let (Some(row), Value::Object(rest)) = (row.as_object_mut(), rest) {
        row.extend(rest);
    }
    row
}

fn fact_row(fact: &Fact) -> Value {
    joined(
        &fact.filing,
        json!({
            "standard": fact.standard,
            "namespace": fact.namespace,
            "tag": fact.tag,
            "dimensions": fact.dimensions,
            "unit": fact.unit,
            "period_start": fact.period_start.map(|date| date.to_string()),
            "period_end": fact.period_end.to_string(),
            "value": fact.value.map(|value| format!("{value:.8}")),
            "text": fact.text,
            "decimals": fact.decimals,
            "scale": fact.scale,
            "statement": fact.statement.map(Statement::name),
            "place_kind": fact.place.kind.name(),
            "place_accession": fact.place.accession,
            "place_document": fact.place.document,
            "place_anchor": fact.place.anchor,
        }),
    )
}

fn line_row(line: &Line) -> Value {
    joined(
        &line.filing,
        json!({
            "role": line.role,
            "title": line.title,
            "statement": line.statement.map(Statement::name),
            "position": line.position,
            "depth": line.depth,
            "namespace": line.namespace,
            "tag": line.tag,
            "label": line.label,
            "heading": line.heading,
            "negated": line.negated,
            "total": line.total,
        }),
    )
}

fn price_row(price: &Price) -> Value {
    let (source, address, reported, reports) = match &price.origin {
        PriceOrigin::Fails { address, reported } => ("fails", address, reported, None),
        PriceOrigin::Holdings {
            address,
            reported,
            reports,
        } => ("holdings", address, reported, Some(reports)),
        // The maintainer tool writes the prices of funds, and its tests read them.
        PriceOrigin::Funds { .. } | PriceOrigin::Typed => panic!("not in this file: {price:?}"),
    };
    json!({
        "ticker": price.ticker,
        "day": price.day.to_string(),
        "value": format!("{:.8}", price.value),
        "source": source,
        "address": address,
        "reported": reported.to_string(),
        "reports": reports,
    })
}

#[test]
fn every_fact_keeps_its_value_and_place() {
    let facts = read_facts(&fixture("facts.parquet")).expect("the facts can be read");
    let rows: Vec<Value> = facts.iter().map(fact_row).collect();
    assert_eq!(Value::Array(rows), expected("facts.json"));
}

#[test]
fn every_line_keeps_its_order_and_text() {
    let lines = read_lines(&fixture("lines.parquet")).expect("the lines can be read");
    let rows: Vec<Value> = lines.iter().map(line_row).collect();
    assert_eq!(Value::Array(rows), expected("lines.json"));
}

#[test]
fn every_price_keeps_its_day_and_source() {
    let prices = read_prices(&fixture("prices.parquet")).expect("the prices can be read");
    let rows: Vec<Value> = prices.iter().map(price_row).collect();
    assert_eq!(Value::Array(rows), expected("prices.json"));
}

#[test]
fn a_file_with_other_columns_is_refused() {
    let error = read_facts(&fixture("lines.parquet")).expect_err("lines are not facts");
    assert!(
        matches!(error, RowError::MissingColumn("standard")),
        "{error}"
    );
    let error = read_facts(&fixture("facts.json")).expect_err("JSON is not Parquet");
    assert!(matches!(error, RowError::Parquet(_)), "{error}");
}
