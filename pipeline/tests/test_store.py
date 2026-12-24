import json
import os
from dataclasses import replace
from datetime import date
from decimal import Decimal
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq
import pytest

from conftest import FIXTURES
from fg_pipeline.config import Config
from fg_pipeline.edgar import Archive, Filing
from fg_pipeline.extract import VERSION, join_company
from fg_pipeline.prices import PRICE_SCHEMA
from fg_pipeline.rows import (
    FACT_SCHEMA,
    LINE_SCHEMA,
    Fact,
    Line,
    Place,
    PlaceKind,
    Statement,
    exact_decimal,
)
from fg_pipeline.store import read_facts, read_lines, write_facts, write_lines
from fg_pipeline.web import Client

OLD = Filing(1, "0000000001-17-000001", "10-K", "2017-11-03", "2017-09-30", "old.htm", False)
NEW = Filing(1, "0000000001-18-000001", "10-K", "2018-11-03", "2018-09-30", "new.htm", True)
ROWS = FIXTURES / "rows"
YEAR = (date(2016, 10, 1), date(2017, 9, 30))


def fact(filing: Filing, value: str | None, kind: PlaceKind, anchor: str | None) -> Fact:
    text = "A text" if value is None else None
    number = None if value is None else Decimal(value)
    place = Place(kind, filing.accession, filing.primary, anchor)
    return Fact("http://x/2017", "Revenues", "", "USD", *YEAR, number, text, -6, 6, Statement.INCOME, place)


def test_every_value_and_place_comes_back(tmp_path: Path) -> None:
    facts = [
        fact(OLD, "229234000000", PlaceKind.MATCHED, "o1200"),
        fact(OLD, "-0.00000001", PlaceKind.STATEMENT, None),
        fact(OLD, "999999999999999999999999999999.99999999", PlaceKind.LATER, "f-1"),
        fact(OLD, None, PlaceKind.INLINE, "f-2"),
        replace(fact(OLD, "1", PlaceKind.STATEMENT, None), period_start=None, unit=None, statement=None),
    ]
    write_facts(tmp_path / "facts.parquet", [(OLD, "us-gaap", facts)])
    assert read_facts(tmp_path / "facts.parquet") == ("us-gaap", facts)


def test_a_number_that_does_not_fit_is_an_error(tmp_path: Path) -> None:
    for value in ("0.000000001", "1000000000000000000000000000000"):
        with pytest.raises((pa.ArrowInvalid, ValueError)):
            write_facts(
                tmp_path / "facts.parquet",
                [(OLD, "us-gaap", [fact(OLD, value, PlaceKind.INLINE, "f-1")])],
            )
    assert not (tmp_path / "facts.parquet").exists()


def test_lines_come_back(tmp_path: Path) -> None:
    lines = [
        Line("role", "Income", Statement.INCOME, 0, 1, "http://x", "Revenues", "Sales", False, True, False)
    ]
    write_lines(tmp_path / "lines.parquet", [(OLD, lines)])
    assert read_lines(tmp_path / "lines.parquet") == lines


def test_an_older_number_gets_the_place_of_a_later_report(config: Config) -> None:
    archive = Archive(config, Client(config))
    for filing, kind, anchor in ((OLD, PlaceKind.STATEMENT, None), (NEW, PlaceKind.INLINE, "f-9")):
        folder = config.data_dir / "reports" / str(VERSION) / filing.accession
        write_lines(folder / "lines.parquet", [(filing, [])])
        write_facts(folder / "facts.parquet", [(filing, "us-gaap", [fact(filing, "5", kind, anchor)])])
        archive.folder(filing).mkdir(parents=True)
        page = {"name": filing.primary, "type": "10-K", "url": "https://x", "sha256": "0", "size": 1}
        (archive.folder(filing) / "manifest.json").write_text(json.dumps({"files": [page]}))
    target = join_company(config, archive, "x", [OLD, NEW])
    places = [found.place for found in read_facts(target / "facts.parquet")[1]]
    assert places == [
        Place(PlaceKind.LATER, NEW.accession, "new.htm", "f-9"),
        Place(PlaceKind.INLINE, NEW.accession, "new.htm", "f-9"),
    ]
    filings = json.loads((target / "filings.json").read_text())
    assert [filing["documents"][0]["name"] for filing in filings] == ["old.htm", "new.htm"]


@pytest.mark.parametrize(
    ("name", "schema"), [("facts", FACT_SCHEMA), ("lines", LINE_SCHEMA), ("prices", PRICE_SCHEMA)]
)
def test_the_app_reads_the_same_rows(name: str, schema: pa.Schema) -> None:
    """The Rust reader compares the same files, so both languages agree on each value.

    After a change of the columns, set `UPDATE_FIXTURES=1` once to write the Parquet file again.
    """
    rows = json.loads((ROWS / f"{name}.json").read_text())
    for row in rows:
        for column in {"filed", "period_start", "period_end", "day", "reported"} & row.keys():
            row[column] = row[column] and date.fromisoformat(row[column])
        if row.get("value") is not None:
            row["value"] = exact_decimal(row["value"])
    expected = pa.Table.from_pylist(rows, schema=schema)
    if os.environ.get("UPDATE_FIXTURES"):
        pq.write_table(expected, ROWS / f"{name}.parquet", compression="zstd")
    assert pq.read_table(ROWS / f"{name}.parquet").equals(expected)
