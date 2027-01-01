"""Cuts published companies into the small companies of the interface tests.

Each one shows cases that others do not have: Boeing has losses, a negative equity and restated numbers,
Netflix has no inventories and a share split, and Cemex reports under IFRS to the CNBV, first in pesos and
then in dollars, with no pages and no prices. The files keep the layout of the published ones, but
only with the filings of some years, the facts that the statements can use, and the parts of the pages
that show them. The result goes to ``apps/client/fixtures/companies``.

The forecast needs many years, so ``apps/client/fixtures/histories`` has the income statements of all filings
of one company. Its archive of pages is empty, and it has no prices.

The published files must be on this device. Start it with ``uv run --frozen python -I cut_companies.py``
in this folder, and then record the answers again. With names of companies after the file, it cuts only those.
``FG_DATA_DIR`` chooses the data folder, as in the pipeline.
"""

import io
import json
import sys
import tarfile
import tomllib
from collections.abc import Iterator
from datetime import date
from hashlib import sha256
from pathlib import Path
from typing import Any

import pyarrow as pa
import pyarrow.parquet as pq
from lxml import html

PIPELINE = Path(__file__).resolve().parent
REPOSITORY = PIPELINE.parent
sys.path.insert(0, str(PIPELINE / "src"))

from fg_pipeline.config import load_config  # noqa: E402
from fg_pipeline.prices import PRICE_SCHEMA  # noqa: E402
from fg_pipeline.rows import FACT_SCHEMA, LINE_SCHEMA  # noqa: E402
from fg_pipeline.store import write_rows  # noqa: E402

TARGET = REPOSITORY / "apps/client/fixtures/companies"
HISTORIES = REPOSITORY / "apps/client/fixtures/histories"
MEASURES = REPOSITORY / "data/measures.toml"

FILED = {
    "ba": (date(2020, 10, 1), date(2022, 10, 31)),
    "nflx": (date(2024, 1, 1), date(2026, 12, 31)),
    "cemex": (date(2018, 7, 1), date(2020, 3, 1)),
}
"""First and last filing date of each company."""

HISTORY = "nflx"
"""The company with all its income statements."""

CONTENTS_LINKS = 5
"""A part of a page with at least this many links to other parts is a table of contents."""

INSTALLED_VERSION = 2
BATCH = 1
"""Number of the batch in the small companies. It stays, so that the names of the files do."""
FILE_MODE = 0o644


def named_tags(value: object) -> Iterator[str]:
    """Yield every tag that the rules name.

    Parameters
    ----------
    value : object
        A value of the parsed rules.

    Yields
    ------
    str
        A text of the rules. Texts that are not tags do no harm.
    """
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for part in value.values():
            yield from named_tags(part)
    elif isinstance(value, list):
        for part in value:
            yield from named_tags(part)


def cut_page(content: bytes, anchors: set[str]) -> bytes:
    """Keep the parts of a page that show some elements, its table of contents and its headings.

    Parameters
    ----------
    content : bytes
        The compressed page.
    anchors : set of str
        Identifiers of the elements to keep.

    Returns
    -------
    bytes
        The smaller page, compressed again.
    """
    page = pa.CompressedInputStream(pa.BufferReader(content), "zstd").read()
    document = html.document_fromstring(page.decode())
    body = document.find("body")
    links = [
        {link.get("href", "")[1:] for link in part.iter("a") if link.get("href", "").startswith("#")}
        for part in body
    ]
    targets = set[str]().union(*(names for names in links if len(names) >= CONTENTS_LINKS))
    for part, names in zip(list(body), links, strict=True):
        inside = {element.get("id") for element in part.iter() if element.get("id")}
        if inside.isdisjoint(anchors | targets) and len(names) < CONTENTS_LINKS:
            body.remove(part)
    doctype = document.getroottree().docinfo.doctype or None
    small = html.tostring(document, encoding="unicode", doctype=doctype)
    return bytes(pa.compress(small.encode(), codec="zstd", asbytes=True))


def write_pages(source: Path, target: Path, facts: list[dict[str, Any]]) -> None:
    """Write the pages that some facts point to.

    Parameters
    ----------
    source : Path
        The published archive.
    target : Path
        The archive to write.
    facts : list of dict
        Rows of the facts.
    """
    anchors: dict[str, set[str]] = {}
    for row in facts:
        name = f"{row['place_accession']}/{row['place_document']}.zst"
        anchors.setdefault(name, set()).update({row["place_anchor"]} - {None})
    with tarfile.open(source) as published, tarfile.open(target, "w", format=tarfile.USTAR_FORMAT) as small:
        for member in published.getmembers():
            file = published.extractfile(member)
            if file is None or member.name not in anchors:
                continue
            page = cut_page(file.read(), anchors[member.name])
            header = tarfile.TarInfo(member.name)
            header.size, header.mode = len(page), FILE_MODE
            small.addfile(header, io.BytesIO(page))


def install(
    target: Path, batch: dict[str, Any], names: dict[str, str], filings: list[dict[str, Any]]
) -> None:
    """Write the list of the files of a small company.

    Parameters
    ----------
    target : Path
        Folder with the files.
    batch : dict
        The published batch.
    names : dict of str
        Name of the file of each kind.
    filings : list of dict
        The filings that the files have.
    """
    files = []
    for kind, name in names.items():
        content = (target / name).read_bytes()
        files.append(
            {"kind": kind, "name": name, "size": len(content), "sha256": sha256(content).hexdigest()}
        )
        print(f"{name}: {len(content):,} bytes")
    installed = {
        "version": INSTALLED_VERSION,
        "batches": [batch | {"number": BATCH, "files": files, "filings": filings}],
    }
    (target / "installed.json").write_text(json.dumps(installed, indent=2) + "\n")


def cut_history(published: Path, company: str) -> None:
    """Write all income statements of one company.

    Every line of a statement stays, because the number of lines decides which filing gives a number.

    Parameters
    ----------
    published : Path
        Folder with the published files.
    company : str
        Identifier of the company.
    """
    catalog = json.loads((published / "list/catalog.json").read_text())
    batch = catalog["companies"][company][0]
    source = published / f"batch-{batch['number']}"
    files = {file["kind"]: source / file["name"] for file in batch["files"]}
    lines = [
        row
        for row in pq.read_table(files["lines"], schema=LINE_SCHEMA).to_pylist()
        if row["statement"] == "income"
    ]
    shown = {(row["accession"], row["namespace"], row["tag"]) for row in lines}
    facts = [
        row
        for row in pq.read_table(files["facts"], schema=FACT_SCHEMA).to_pylist()
        if not row["dimensions"] and (row["accession"], row["namespace"], row["tag"]) in shown
    ]
    target = HISTORIES / company
    target.mkdir(parents=True, exist_ok=True)
    names = {kind: f"{company}-{BATCH}-{kind}.parquet" for kind in ("facts", "lines")}
    write_rows(target / names["facts"], FACT_SCHEMA, facts)
    write_rows(target / names["lines"], LINE_SCHEMA, lines)
    names["pages"] = f"{company}-{BATCH}-pages.tar"
    with tarfile.open(target / names["pages"], "w", format=tarfile.USTAR_FORMAT):
        pass
    install(target, batch, names, batch["filings"])


def columns_of(path: Path, usual: pa.Schema) -> pa.Schema:
    """Return the columns of a published file.

    Parameters
    ----------
    path : Path
        The published file.
    usual : pyarrow.Schema
        Columns that the pipeline of this repository writes.

    Returns
    -------
    pyarrow.Schema
        The usual columns when the file has them, and else the columns of the file. A file of another source
        names its source and has no number of the SEC.
    """
    own = pq.read_schema(path)
    return usual if own.names == usual.names else own


def cut(published: Path, company: str, first: date, last: date) -> None:
    """Write one small company.

    Parameters
    ----------
    published : Path
        Folder with the published files.
    company : str
        Identifier of the company.
    first : date
        Date of the first filing to keep.
    last : date
        Date of the last filing to keep.
    """
    catalog = json.loads((published / "list/catalog.json").read_text())
    batches = catalog["companies"][company]
    batch = batches[0]
    newest = {
        file["kind"]: published / f"batch-{one['number']}" / file["name"]
        for one in batches
        for file in one["files"]
        if one is batch or file["kind"] == "prices"
    }
    filings = [one for one in batch["filings"] if first <= date.fromisoformat(one["filed"]) <= last]
    kept = {filing["accession"] for filing in filings}

    line_columns = columns_of(newest["lines"], LINE_SCHEMA)
    fact_columns = columns_of(newest["facts"], FACT_SCHEMA)
    lines = [
        row
        for row in pq.read_table(newest["lines"], schema=line_columns).to_pylist()
        if row["accession"] in kept and row["statement"]
    ]
    ruled = set(named_tags(tomllib.loads(MEASURES.read_text()))) - {row["tag"] for row in lines}
    facts = [
        row
        for row in pq.read_table(newest["facts"], schema=fact_columns).to_pylist()
        if row["accession"] in kept
        and row["value"] is not None
        and (row["statement"] or (row["tag"] in ruled and not row["dimensions"]))
    ]
    for row in facts:
        if row["place_accession"] not in kept:
            row |= {"place_kind": "statement", "place_accession": row["accession"], "place_anchor": None}
            row["place_document"] = next(
                one["documents"][0]["name"] for one in filings if one["accession"] == row["accession"]
            )

    target = TARGET / company
    target.mkdir(parents=True, exist_ok=True)
    names = {kind: f"{company}-{BATCH}-{path.name.split('-', 2)[2]}" for kind, path in newest.items()}
    if "prices" in newest:
        price_columns = columns_of(newest["prices"], PRICE_SCHEMA)
        prices = pq.read_table(newest["prices"], schema=price_columns).to_pylist()
        kept_prices = [row for row in prices if first <= row["day"] <= last]
        write_rows(target / names["prices"], price_columns, kept_prices)
    write_rows(target / names["facts"], fact_columns, facts)
    write_rows(target / names["lines"], line_columns, lines)
    if "pages" in newest:
        write_pages(newest["pages"], target / names["pages"], facts)
    install(target, batch, names, filings)
    print(f"{company}: {len(filings)} filings, {len(facts)} facts, {len(lines)} lines")


if __name__ == "__main__":
    wanted = sys.argv[1:] or list(FILED)
    for company in wanted:
        first, last = FILED[company]
        cut(load_config().data_dir / "published", company, first, last)
    if HISTORY in wanted:
        cut_history(load_config().data_dir / "published", HISTORY)
