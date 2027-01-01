"""The companies of the app, read from `data/companies.toml` and checked against the SEC."""

import tomllib
from collections.abc import Sequence
from dataclasses import dataclass
from datetime import date, timedelta
from pathlib import Path
from typing import Any

from fg_pipeline.edgar import Filing

COMPANIES_FILE = Path(__file__).resolve().parents[3] / "data" / "companies.toml"
# A 52 or 53 week year can end some days after its month. These days are taken off first.
_LATE_DAYS = timedelta(days=10)


class CompanyError(Exception):
    """The list of companies is wrong, or it does not agree with the SEC."""


@dataclass(frozen=True)
class Identifier:
    """An identifier of a company at the SEC, with the filing dates that count.

    Attributes
    ----------
    cik : int
        The identifier.
    first, last : str or None
        First and last filing date. None means no limit.
    """

    cik: int
    first: str | None
    last: str | None

    def covers(self, filed: str) -> bool:
        """Tell whether a filing date belongs to the company.

        Parameters
        ----------
        filed : str
            The date.

        Returns
        -------
        bool
            True when it is inside the limits.
        """
        return (self.first is None or filed >= self.first) and (self.last is None or filed <= self.last)


@dataclass(frozen=True)
class Company:
    """One company of the app.

    Attributes
    ----------
    id : str
        Name of its files, for example `aapl`.
    name : str
        Name that the app shows.
    identifiers : tuple of Identifier
        Its identifiers at the SEC, the oldest first.
    exchange : str
        Main exchange.
    sic : int
        Industry code of the SEC.
    tickers : tuple of str
        Symbols of its listed classes of common stock.
    first_fiscal_year : int
        First fiscal year with all reports.
    fiscal_year_end_month : int
        Month near which its fiscal year ends.
    """

    id: str
    name: str
    identifiers: tuple[Identifier, ...]
    exchange: str
    sic: int
    tickers: tuple[str, ...]
    first_fiscal_year: int
    fiscal_year_end_month: int

    def needs(self, filing: Filing) -> bool:
        """Tell whether the app needs a report.

        The annual report before the first fiscal year is needed too, because it has the opening balances.

        Parameters
        ----------
        filing : Filing
            The report.

        Returns
        -------
        bool
            True when the report belongs to the company and is not too old.
        """
        owner = next((item for item in self.identifiers if item.cik == filing.cik), None)
        if owner is None or not owner.covers(filing.filed):
            return False
        year = self.fiscal_year(date.fromisoformat(filing.period))
        annual = filing.form.startswith("10-K")
        return year >= self.first_fiscal_year or (annual and year == self.first_fiscal_year - 1)

    def fiscal_year(self, period_end: date) -> int:
        """Return the fiscal year of a report. It has the number of the calendar year in which it ends.

        Parameters
        ----------
        period_end : date
            Last day of the reported period.

        Returns
        -------
        int
            The fiscal year.
        """
        day = period_end - _LATE_DAYS
        return day.year + (day.month > self.fiscal_year_end_month)


def load_companies(path: Path = COMPANIES_FILE) -> dict[str, Company]:
    """Read the companies that file with the SEC.

    The list also has companies of other countries. Their reports come from Scriptorium, so this pipeline
    leaves them out and never asks the SEC for them.

    Parameters
    ----------
    path : Path
        A TOML file with the shape of `data/companies.toml`.

    Returns
    -------
    dict
        The companies with an identifier at the SEC by their `id`, in the order of the file.

    Raises
    ------
    CompanyError
        If a company appears twice, or if a company of the SEC has no industry code.
    """
    raw = tomllib.loads(path.read_text(encoding="utf-8"))
    companies: dict[str, Company] = {}
    seen: set[str] = set()
    for item in raw["company"]:
        if item["id"] in seen:
            raise CompanyError(f"{item['id']} appears twice")
        seen.add(item["id"])
        if not item.get("ciks"):
            continue
        if "sic" not in item["industry"]:
            raise CompanyError(f"{item['id']} has no industry code of the SEC")
        companies[item["id"]] = Company(
            id=item["id"],
            name=item["name"],
            identifiers=tuple(
                Identifier(entry["cik"], entry.get("from"), entry.get("until")) for entry in item["ciks"]
            ),
            exchange=item["exchange"],
            sic=item["industry"]["sic"],
            tickers=tuple(share["ticker"] for share in item["shares"] if "ticker" in share),
            first_fiscal_year=raw["first_fiscal_year"],
            fiscal_year_end_month=item["fiscal_year_end_month"],
        )
    return companies


def check_company(company: Company, submissions: dict[str, Any]) -> list[str]:
    """Compare a company with what the SEC says about its newest identifier.

    Parameters
    ----------
    company : Company
        The company.
    submissions : dict
        Answer of the SEC for the identifier.

    Returns
    -------
    list of str
        The differences, empty when everything agrees.
    """
    listed = dict(zip(submissions["tickers"], submissions["exchanges"], strict=True))
    problems = [
        f"{company.id}: {ticker} is {listed.get(ticker, 'not listed')} at the SEC, not {company.exchange}"
        for ticker in company.tickers
        if listed.get(ticker) != company.exchange
    ]
    if int(submissions["sic"]) != company.sic:
        problems.append(f"{company.id}: industry {submissions['sic']} at the SEC, not {company.sic}")
    end = int(submissions["fiscalYearEnd"][:2]), int(submissions["fiscalYearEnd"][2:])
    # The SEC gives the last day of the current year, which can be some days into the next month.
    month = (date(2000, *end) - _LATE_DAYS).month
    if month != company.fiscal_year_end_month:
        problems.append(f"{company.id}: the fiscal year ends in month {month} at the SEC")
    return problems


def select(companies: dict[str, Company], names: Sequence[str]) -> list[Company]:
    """Choose companies by their `id`.

    Parameters
    ----------
    companies : dict
        All companies.
    names : sequence of str
        The wanted ones. Empty means all.

    Returns
    -------
    list of Company
        The chosen ones.

    Raises
    ------
    CompanyError
        If a name is not in the list.
    """
    unknown = sorted(set(names) - companies.keys())
    if unknown:
        raise CompanyError(f"not in the list of companies: {unknown}")
    return [companies[name] for name in names] if names else list(companies.values())
