"""Writes what the SEC itself read from the same filings, to compare it with our own rows."""

from collections.abc import Iterator
from datetime import date
from decimal import Decimal
from pathlib import Path
from typing import Any

from fg_pipeline.companies import Company
from fg_pipeline.config import Config
from fg_pipeline.edgar import Archive
from fg_pipeline.rows import FACT_SCHEMA, PlaceKind
from fg_pipeline.run import read_plan
from fg_pipeline.store import write_rows

REFERENCE = "reference.parquet"
_STANDARD = "sec-api"


def parse_reference(cik: int, answer: dict[str, Any]) -> Iterator[dict[str, Any]]:
    """Read the numbers from an answer of the SEC.

    Parameters
    ----------
    cik : int
        Identifier of the company.
    answer : dict
        The answer, with exact decimals.

    Yields
    ------
    dict
        One row for each number, with the columns of our facts.
    """
    for namespace, tags in answer["facts"].items():
        for tag, content in tags.items():
            for unit, entries in content["units"].items():
                for entry in entries:
                    start = entry.get("start")
                    yield {
                        "cik": cik,
                        "accession": entry["accn"],
                        "form": entry["form"],
                        "filed": date.fromisoformat(entry["filed"]),
                        "standard": _STANDARD,
                        "namespace": namespace,
                        "tag": tag,
                        "dimensions": "",
                        "unit": unit,
                        "period_start": date.fromisoformat(start) if start else None,
                        "period_end": date.fromisoformat(entry["end"]),
                        "value": Decimal(entry["val"]),
                        "text": None,
                        "decimals": None,
                        "scale": 0,
                        "statement": None,
                        "place_kind": PlaceKind.STATEMENT.value,
                        "place_accession": entry["accn"],
                        "place_document": "",
                        "place_anchor": None,
                    }


def write_reference(config: Config, archive: Archive, company: Company) -> Path:
    """Download the numbers of the SEC for the reports of a company.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    archive : Archive
        The original files.
    company : Company
        The company.

    Returns
    -------
    Path
        The Parquet file, next to the facts of the company.
    """
    ours = {filing.accession for filing in read_plan(config, company)}
    rows = [
        row
        for cik in dict.fromkeys(item.cik for item in company.identifiers)
        for row in parse_reference(cik, archive.company_facts(cik))
        if row["accession"] in ours
    ]
    path = config.data_dir / "companies" / company.id / REFERENCE
    write_rows(path, FACT_SCHEMA, rows)
    return path
