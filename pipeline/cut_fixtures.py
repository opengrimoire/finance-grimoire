"""Cuts real filings into small test files.

The tests of the periods use income statements, see ``crates/fg-data/tests/periods.rs``. The tests of the
ratios use all statements of a few years, see ``crates/fg-data/tests/ratios.rs``. The local data folder must
have the companies. Start it with ``uv run --frozen python -I cut_fixtures.py`` in this folder.
"""

import sys
from datetime import date, timedelta
from pathlib import Path
from typing import Any

import pyarrow.parquet as pq

PIPELINE = Path(__file__).resolve().parent
sys.path.insert(0, str(PIPELINE / "src"))

from fg_pipeline.config import load_config  # noqa: E402
from fg_pipeline.prices import PRICE_SCHEMA  # noqa: E402
from fg_pipeline.rows import FACT_SCHEMA, LINE_SCHEMA  # noqa: E402
from fg_pipeline.store import write_rows  # noqa: E402

FIXTURES = PIPELINE.parent / "crates/fg-data/tests/fixtures"
TARGET = FIXTURES / "periods"

FILED = {
    "aapl": (date(2016, 10, 1), date(2019, 12, 31)),
    "dis": (date(2017, 11, 1), date(2019, 12, 31)),
    "jnj": (date(2022, 2, 1), date(2025, 3, 31)),
    "msft": (date(2016, 7, 1), date(2019, 9, 30)),
    "nke": (date(2024, 7, 1), date(2025, 8, 31)),
    "pfe": (date(2019, 2, 1), date(2022, 3, 31)),
    "ups": (date(2017, 1, 1), date(2018, 12, 31)),
}
"""First and last filing date of each company."""

ANNUAL = {"wmt": (date(2023, 3, 1), date(2025, 3, 31))}
"""First and last filing date of the annual reports for the ratios."""

SHARES = "EntityCommonStockSharesOutstanding"
"""Tag of the number of shares on the first page of a filing."""

PRICE_WAIT = timedelta(days=31)
"""How long after a filing its price can come."""


def cut(company: str, first: date, last: date) -> None:
    """Write the income statements of one company.

    Parameters
    ----------
    company : str
        Identifier of the company.
    first : date
        Date of the first filing to keep.
    last : date
        Date of the last filing to keep.
    """
    source = load_config().data_dir / "companies" / company
    lines = [
        row
        for row in pq.read_table(source / "lines.parquet", schema=LINE_SCHEMA).to_pylist()
        if row["statement"] == "income" and first <= row["filed"] <= last
    ]
    shown = {(row["accession"], row["namespace"], row["tag"]) for row in lines}
    facts = [
        row
        for row in pq.read_table(source / "facts.parquet", schema=FACT_SCHEMA).to_pylist()
        if not row["dimensions"] and (row["accession"], row["namespace"], row["tag"]) in shown
    ]
    write_rows(TARGET / company / "lines.parquet", LINE_SCHEMA, lines)
    write_rows(TARGET / company / "facts.parquet", FACT_SCHEMA, facts)
    print(f"{company}: {len(facts)} facts, {len(lines)} lines")


def cut_annual(company: str, first: date, last: date) -> None:
    """Write the statements, the numbers of shares and the prices around the annual reports of one company.

    Parameters
    ----------
    company : str
        Identifier of the company.
    first : date
        Date of the first filing to keep.
    last : date
        Date of the last filing to keep.
    """
    source = load_config().data_dir / "companies" / company

    def is_kept(row: dict[str, Any]) -> bool:
        return bool(row["form"] == "10-K" and first <= row["filed"] <= last)

    lines = [
        row
        for row in pq.read_table(source / "lines.parquet", schema=LINE_SCHEMA).to_pylist()
        if is_kept(row) and row["statement"] in ("income", "balance", "cash_flow")
    ]
    shown = {(row["accession"], row["namespace"], row["tag"]) for row in lines}
    facts = [
        row
        for row in pq.read_table(source / "facts.parquet", schema=FACT_SCHEMA).to_pylist()
        if is_kept(row)
        and not row["dimensions"]
        and (row["tag"] == SHARES or (row["accession"], row["namespace"], row["tag"]) in shown)
    ]
    days = {row["filed"] for row in lines}
    prices = [
        row
        for row in pq.read_table(source / "prices.parquet", schema=PRICE_SCHEMA).to_pylist()
        if any(day <= row["day"] <= day + PRICE_WAIT for day in days)
    ]
    folder = FIXTURES / "ratios" / company
    write_rows(folder / "lines.parquet", LINE_SCHEMA, lines)
    write_rows(folder / "facts.parquet", FACT_SCHEMA, facts)
    write_rows(folder / "prices.parquet", PRICE_SCHEMA, prices)
    print(f"{company}: {len(facts)} facts, {len(lines)} lines, {len(prices)} prices")


if __name__ == "__main__":
    for company, (first, last) in FILED.items():
        cut(company, first, last)
    for company, (first, last) in ANNUAL.items():
        cut_annual(company, first, last)
