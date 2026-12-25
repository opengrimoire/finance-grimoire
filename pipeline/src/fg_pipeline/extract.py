"""Turns the original files of a company into its Parquet files."""

import json
import logging
import re
from collections.abc import Sequence
from dataclasses import asdict
from pathlib import Path

from fg_pipeline.config import Config
from fg_pipeline.edgar import Archive, Filing, StoredFile
from fg_pipeline.facts import read_inline, read_instance, standard_of
from fg_pipeline.match import add_later_places, match_facts
from fg_pipeline.report import ReportError, open_report
from fg_pipeline.statements import fact_labels, read_lines
from fg_pipeline.store import read_facts, write_facts, write_lines
from fg_pipeline.store import read_lines as read_stored_lines
from fg_pipeline.tables import read_tables
from fg_pipeline.web import Client, write_atomically

# A new number makes every report be extracted again. Raise it when the rows of a report change.
VERSION = 3
# Name of the language of the marks. A document without it has none.
_MARKS = b"http://www.xbrl.org/2013/inlineXBRL"
_LINKBASE = re.compile(r"_(?:cal|def|lab|pre|ref)\.xml$", re.IGNORECASE)
_log = logging.getLogger(__name__)


def report_folder(config: Config, filing: Filing) -> Path:
    """Return the folder of the result of a report.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    filing : Filing
        The report.

    Returns
    -------
    Path
        The folder. It has `facts.parquet` when the report is done.
    """
    return config.data_dir / "reports" / str(VERSION) / filing.accession


def extract_report(config: Config, client: Client, archive: Archive, filing: Filing) -> Path:
    """Extract one report, unless it is already done.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for the downloads.
    archive : Archive
        The original files.
    filing : Filing
        The report.

    Returns
    -------
    Path
        Folder with `facts.parquet` and `lines.parquet`.
    """
    folder = report_folder(config, filing)
    if (folder / "facts.parquet").exists():
        return folder
    files = archive.fetch(filing)
    source = archive.folder(filing)
    documents = [name for name, file in files.items() if _is_shown(filing, file)]
    with open_report(config, client, report_files(filing, files, source)) as report:
        lines = read_lines(report)
        standard = standard_of(report)
        if filing.inline:
            facts = read_inline(report, filing.accession, lines)
        else:
            facts = read_instance(report, filing.accession, filing.primary)
            tables = [
                table for name in documents for table in read_tables((source / name).read_bytes(), name)
            ]
            facts = match_facts(facts, fact_labels(report), lines, tables)
    write_lines(folder / "lines.parquet", [(filing, lines)])
    # The facts come last: their file says that the report is done.
    write_facts(folder / "facts.parquet", [(filing, standard, facts)])
    _log.info("%s %s %s: %d facts", filing.accession, filing.form, filing.period, len(facts))
    return folder


def join_company(config: Config, archive: Archive, name: str, filings: Sequence[Filing]) -> Path:
    """Join the extracted reports of a company.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    archive : Archive
        The original files.
    name : str
        Name of the folder of the company.
    filings : sequence of Filing
        Its reports, oldest first.

    Returns
    -------
    Path
        Folder with `facts.parquet`, `lines.parquet` and `filings.json`.

    Raises
    ------
    ReportError
        If the company has no report, because an empty result would replace a good one.
    """
    if not filings:
        raise ReportError(f"{name} has no reports")
    folders = [report_folder(config, filing) for filing in filings]
    reports = [read_facts(folder / "facts.parquet") for folder in folders]
    facts = []
    for number, (filing, (standard, found)) in enumerate(zip(filings, reports, strict=True)):
        if not filing.inline:
            found = add_later_places(found, (after for _, after in reports[number + 1 :]))
        facts.append((filing, standard, found))
    target = config.data_dir / "companies" / name
    write_facts(target / "facts.parquet", facts)
    write_lines(
        target / "lines.parquet",
        (
            (filing, read_stored_lines(folder / "lines.parquet"))
            for filing, folder in zip(filings, folders, strict=True)
        ),
    )
    documents = [
        asdict(filing)
        | {
            "folder": str(archive.folder(filing)),
            "documents": [
                asdict(file) for file in archive.stored(filing).values() if _is_shown(filing, file)
            ],
        }
        for filing in filings
    ]
    write_atomically(target / "filings.json", json.dumps(documents, indent=1).encode())
    return target


def report_files(filing: Filing, files: dict[str, StoredFile], folder: Path) -> list[Path]:
    """Return the files that have the facts.

    Parameters
    ----------
    filing : Filing
        The report.
    files : dict
        Its files by name.
    folder : Path
        Folder of the files.

    Returns
    -------
    list of Path
        The instance of an older report. Otherwise every document with marks, with the main one first.

    Raises
    ------
    ReportError
        If an older report does not have exactly one instance.
    """
    if filing.inline:
        exhibits = [
            folder / name
            for name, file in files.items()
            if name != filing.primary and _is_shown(filing, file) and _MARKS in (folder / name).read_bytes()
        ]
        return [folder / filing.primary, *exhibits]
    instances = [
        name
        for name, file in files.items()
        if file.type == "EX-101.INS" and name.endswith(".xml") and not _LINKBASE.search(name)
    ]
    if len(instances) != 1:
        raise ReportError(f"{filing.accession} has {len(instances)} instances")
    return [folder / instances[0]]


def _is_shown(filing: Filing, file: StoredFile) -> bool:
    """Tell whether the app can open the document. An exhibit 13 holds the statements of some reports."""
    return file.name == filing.primary or file.type.startswith("EX-13")
