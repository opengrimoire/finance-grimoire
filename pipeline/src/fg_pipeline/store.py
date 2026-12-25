"""Writes and reads the Parquet files of the pipeline."""

from collections.abc import Iterable, Sequence
from dataclasses import asdict
from datetime import date
from pathlib import Path
from typing import Any

import pyarrow as pa
import pyarrow.parquet as pq

from fg_pipeline.edgar import Filing
from fg_pipeline.rows import FACT_SCHEMA, LINE_SCHEMA, Fact, Line, Place, PlaceKind, Statement, fact_row
from fg_pipeline.web import write_atomically


def filing_columns(filing: Filing) -> dict[str, Any]:
    """Return the columns that every row of a filing has.

    Parameters
    ----------
    filing : Filing
        The filing.

    Returns
    -------
    dict
        Values by column name.
    """
    return {
        "cik": filing.cik,
        "accession": filing.accession,
        "form": filing.form,
        "filed": date.fromisoformat(filing.filed),
    }


def write_facts(path: Path, reports: Iterable[tuple[Filing, str, Sequence[Fact]]]) -> None:
    """Write the facts of some reports.

    Parameters
    ----------
    path : Path
        File to create or replace.
    reports : iterable of tuple
        Each filing with its accounting standard and its facts.
    """
    rows = [
        filing_columns(filing) | {"standard": standard} | fact_row(fact)
        for filing, standard, facts in reports
        for fact in facts
    ]
    write_rows(path, FACT_SCHEMA, rows)


def write_lines(path: Path, reports: Iterable[tuple[Filing, Sequence[Line]]]) -> None:
    """Write the statement lines of some reports.

    Parameters
    ----------
    path : Path
        File to create or replace.
    reports : iterable of tuple
        Each filing with its lines.
    """
    write_rows(
        path,
        LINE_SCHEMA,
        [filing_columns(filing) | asdict(line) for filing, lines in reports for line in lines],
    )


def read_facts(path: Path) -> tuple[str, list[Fact]]:
    """Read the facts of one report.

    Parameters
    ----------
    path : Path
        A file with the facts of one filing.

    Returns
    -------
    tuple
        The accounting standard, and the facts in their order.
    """
    rows = pq.read_table(path, schema=FACT_SCHEMA).to_pylist()
    names = [name for name in Fact.__dataclass_fields__ if name not in {"place", "statement"}]
    facts = [
        Fact(
            **{name: row[name] for name in names},
            statement=Statement(row["statement"]) if row["statement"] else None,
            place=Place(
                PlaceKind(row["place_kind"]),
                row["place_accession"],
                row["place_document"],
                row["place_anchor"],
            ),
        )
        for row in rows
    ]
    return (str(rows[0]["standard"]) if rows else ""), facts


def read_lines(path: Path) -> list[Line]:
    """Read the statement lines of one report.

    Parameters
    ----------
    path : Path
        A file with the lines of one filing.

    Returns
    -------
    list of Line
        The lines in their order.
    """
    rows = pq.read_table(path, schema=LINE_SCHEMA).to_pylist()
    names = [name for name in Line.__dataclass_fields__ if name != "statement"]
    return [
        Line(
            **{name: row[name] for name in names},
            statement=Statement(row["statement"]) if row["statement"] else None,
        )
        for row in rows
    ]


def write_rows(path: Path, schema: pa.Schema, rows: list[dict[str, Any]]) -> None:
    """Write rows to a Parquet file. The same rows give the same bytes.

    Parameters
    ----------
    path : Path
        File to create or replace.
    schema : pyarrow.Schema
        Columns of the file.
    rows : list of dict
        One value for each column.
    """
    # A decimal that does not fit the column is an error here, never a rounded value.
    table = pa.Table.from_pylist(rows, schema=schema)
    content = pa.BufferOutputStream()
    pq.write_table(table, content, compression="zstd", compression_level=12)
    path.parent.mkdir(parents=True, exist_ok=True)
    write_atomically(path, content.getvalue().to_pybytes())
