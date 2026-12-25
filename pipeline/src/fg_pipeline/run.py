"""Runs the pipeline for many companies. Each step can stop at any moment and go on later."""

import functools
import json
import logging
import subprocess
import sys
from collections.abc import Sequence
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict
from datetime import date
from pathlib import Path

from fg_pipeline.companies import Company, CompanyError, check_company
from fg_pipeline.config import Config
from fg_pipeline.edgar import Archive, Filing
from fg_pipeline.extract import extract_report, join_company, report_folder
from fg_pipeline.web import Client, write_atomically

_log = logging.getLogger(__name__)
_LAST_LINES = 3


def plan_path(config: Config, company: Company) -> Path:
    """Return the file with the reports that a company needs.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    company : Company
        The company.

    Returns
    -------
    Path
        The file. `download` writes it.
    """
    return config.data_dir / "plans" / f"{company.id}.json"


def read_plan(config: Config, company: Company) -> list[Filing]:
    """Read which reports a company needs.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    company : Company
        The company.

    Returns
    -------
    list of Filing
        Its reports with data, oldest first.

    Raises
    ------
    CompanyError
        If nothing was downloaded yet.
    """
    path = plan_path(config, company)
    if not path.exists():
        raise CompanyError(f"{company.id} was not downloaded yet")
    return [Filing(**entry) for entry in json.loads(path.read_text(encoding="utf-8"))]


def download(config: Config, archive: Archive, companies: Sequence[Company]) -> list[str]:
    """Check each company against the SEC and download its reports.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    archive : Archive
        The original files.
    companies : sequence of Company
        The companies.

    Returns
    -------
    list of str
        What the user must know: differences with the SEC, and quarters without a report.
    """
    notes: list[str] = []
    for company in companies:
        notes.extend(check_company(company, archive.submissions(company.identifiers[-1].cik)))
        since = f"{company.first_fiscal_year - 1}-01-01"
        listed = archive.list_filings([item.cik for item in company.identifiers], since)
        needed = [filing for filing in listed if company.needs(filing)]
        for filing in needed:
            if not filing.xbrl:
                notes.append(
                    f"{company.id}: {filing.form} of {filing.filed} has no data ({filing.accession})"
                )
        filings = [filing for filing in needed if filing.xbrl]
        notes.extend(f"{company.id}: {gap}" for gap in missing_quarters(company, filings))
        for filing in filings:
            archive.fetch(filing)
        path = plan_path(config, company)
        path.parent.mkdir(parents=True, exist_ok=True)
        write_atomically(path, json.dumps([asdict(filing) for filing in filings], indent=1).encode())
        _log.info("%s: %d reports", company.id, len(filings))
    return notes


def missing_quarters(company: Company, filings: Sequence[Filing]) -> list[str]:
    """Find fiscal years without their annual report or without three quarterly ones.

    Parameters
    ----------
    company : Company
        The company.
    filings : sequence of Filing
        Its reports.

    Returns
    -------
    list of str
        One sentence for each gap. The current year is still open, so it needs no annual report.
    """
    found: dict[int, dict[str, set[str]]] = {}
    for filing in filings:
        year = company.fiscal_year(date.fromisoformat(filing.period))
        kind = "10-K" if filing.form.startswith("10-K") else "10-Q"
        found.setdefault(year, {"10-K": set(), "10-Q": set()})[kind].add(filing.period)
    gaps = []
    newest = max(found, default=company.first_fiscal_year)
    for year in range(company.first_fiscal_year - 1, newest + 1):
        reports = found.get(year, {"10-K": set(), "10-Q": set()})
        if not reports["10-K"] and year < newest:
            gaps.append(f"no annual report of fiscal year {year}")
        quarters = len(reports["10-Q"])
        if company.first_fiscal_year <= year < newest and quarters != 3:
            gaps.append(f"{quarters} quarterly reports in fiscal year {year}")
    return gaps


def extract(config: Config, archive: Archive, companies: Sequence[Company], workers: int) -> dict[str, str]:
    """Extract every report that is not done yet, and join the reports of each company.

    Each report runs in its own process: Arelle does not give memory back, and a report that needs too much
    must not stop the others.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    archive : Archive
        The original files.
    companies : sequence of Company
        The companies.
    workers : int
        How many reports run at the same time.

    Returns
    -------
    dict
        The error of each report that failed. Its company is not joined.
    """
    failures: dict[str, str] = {}
    for company in companies:
        filings = read_plan(config, company)
        waiting = [
            filing for filing in filings if not (report_folder(config, filing) / "facts.parquet").exists()
        ]
        run = functools.partial(_extract_apart, company)
        with ThreadPoolExecutor(workers) as pool:
            errors = dict(zip(waiting, pool.map(run, waiting), strict=True))
        failed = {filing.accession: error for filing, error in errors.items() if error is not None}
        failures.update(failed)
        if not failed:
            join_company(config, archive, company.id, filings)
        _log.info("%s: %d reports, %d new, %d failed", company.id, len(filings), len(waiting), len(failed))
    return failures


def extract_one(config: Config, client: Client, archive: Archive, company: Company, accession: str) -> Path:
    """Extract one report of the plan.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for files of taxonomies.
    archive : Archive
        The original files.
    company : Company
        The company.
    accession : str
        Identifier of the report.

    Returns
    -------
    Path
        Folder with the result.

    Raises
    ------
    CompanyError
        If the plan does not have the report.
    """
    filing = next((one for one in read_plan(config, company) if one.accession == accession), None)
    if filing is None:
        raise CompanyError(f"{accession} is not a report of {company.id}")
    return extract_report(config, client, archive, filing)


def _extract_apart(company: Company, filing: Filing) -> str | None:
    """Extract a report in a new process. Returns its error, or None."""
    program = str(Path(__file__).resolve().parents[2] / "run.py")
    command = [sys.executable, "-I", program, "extract", company.id, "--accession", filing.accession]
    done = subprocess.run(command, capture_output=True, text=True, check=False)  # noqa: S603, our own program
    if done.returncode == 0:
        return None
    lines = done.stderr.strip().splitlines() or [f"ended with code {done.returncode}"]
    error = " ".join(lines[-_LAST_LINES:])
    _log.error("%s %s %s: %s", filing.accession, filing.form, filing.period, lines[-1])
    return error
