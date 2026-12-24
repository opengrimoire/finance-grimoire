"""Reads the price of a share at the end of a quarter from the reports of funds (Form 13F).

Each report gives the value and the number of the shares that a fund has, so their quotient is the price.
"""

import re
import zipfile
from calendar import monthrange
from collections import defaultdict
from collections.abc import Iterable, Iterator
from dataclasses import asdict, dataclass
from datetime import date, datetime, timedelta
from decimal import Decimal
from pathlib import Path
from statistics import median
from urllib.parse import urljoin

import pyarrow as pa
import pyarrow.parquet as pq

from fg_pipeline.config import Config
from fg_pipeline.market import MarketError
from fg_pipeline.store import write_rows
from fg_pipeline.web import Client

_LINK = re.compile(r'href="([^"]*/([^"/]+)_form13f\.zip)"')
_QUARTER = re.compile(r"(\d{4})q([1-4])")
_WINDOW = re.compile(r"(\d{2}[a-z]{3}\d{4})-(\d{2}[a-z]{3}\d{4})")
# A fund has 45 days after the end of a quarter to send its report.
_DEADLINE = timedelta(days=45)
# From this day on, a report has dollars. Older ones have thousands of dollars.
_WHOLE_DOLLARS = date(2023, 1, 3)
_THOUSAND = 1000
# A smaller value in thousands of dollars is too rough: it can be wrong by more than 0.05%.
_SMALLEST_VALUE = 1_000_000
# With fewer reports, one wrong report could decide the price.
_FEWEST_REPORTS = 50
_CENT = Decimal("0.01")
_SUBMISSIONS, _HOLDINGS = "SUBMISSION.tsv", "INFOTABLE.tsv"
_SHARES = "SH"

# The file of a quarter says which shares it looked for. After a new company it is made again.
_WANTED = b"cusips"

HOLDING_SCHEMA = pa.schema(
    [
        pa.field("cusip", pa.string(), nullable=False),
        pa.field("filed", pa.date32(), nullable=False),
        pa.field("value", pa.int64(), nullable=False),
        pa.field("shares", pa.int64(), nullable=False),
    ]
)


@dataclass(frozen=True)
class QuarterPrice:
    """The price of a security at the end of a quarter.

    Attributes
    ----------
    value : Decimal
        Median of the reports in US dollars, with two decimals.
    reports : int
        How many holdings it comes from.
    """

    value: Decimal
    reports: int


def quarter_ends(first: date, last: date) -> list[date]:
    """List the ends of the calendar quarters between two days.

    Parameters
    ----------
    first, last : date
        The days. Both can be in the list.

    Returns
    -------
    list of date
        The last day of each quarter, the oldest first.
    """
    ends = (
        date(year, month, monthrange(year, month)[1])
        for year in range(first.year, last.year + 1)
        for month in (3, 6, 9, 12)
    )
    return [end for end in ends if first <= end <= last]


def find_files(config: Config, client: Client) -> list[tuple[date, date, str]]:
    """Read which files the SEC has.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for the SEC.

    Returns
    -------
    list of tuple
        First and last filing day of each file, and its address.

    Raises
    ------
    MarketError
        If a name does not say its days.
    """
    page = client.get(config.holdings_url).decode("utf-8")
    return [(*_days(name), urljoin(config.holdings_url, link)) for link, name in _LINK.findall(page)]


def _days(name: str) -> tuple[date, date]:
    """Return the filing days of a file, from a name such as `2022q2` or `01mar2025-31may2025`."""
    if quarter := _QUARTER.fullmatch(name):
        year, last_month = int(quarter[1]), 3 * int(quarter[2])
        return date(year, last_month - 2, 1), date(year, last_month, monthrange(year, last_month)[1])
    if window := _WINDOW.fullmatch(name):
        first, last = (datetime.strptime(day, "%d%b%Y").date() for day in window.groups())
        return first, last
    raise MarketError(f"the file {name} does not say its days")


def fetch_quarter(
    config: Config,
    client: Client,
    files: Iterable[tuple[date, date, str]],
    end: date,
    cusips: Iterable[str],
) -> tuple[str, Path] | None:
    """Get the holdings of our shares at the end of a quarter. The large file does not stay on the disk.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for the SEC.
    files : iterable of tuple
        The files of the SEC.
    end : date
        Last day of the quarter.
    cusips : iterable of str
        Identifiers of our shares.

    Returns
    -------
    tuple or None
        Address of the file of the SEC, and the file with our rows. None if the SEC has no such file yet.
    """
    deadline = end + _DEADLINE
    url = next((url for first, last, url in files if first <= deadline <= last), None)
    if url is None:
        return None
    folder = config.data_dir / "sec" / "holdings"
    path = folder / f"{end}.parquet"
    wanted = frozenset(cusips)
    schema = HOLDING_SCHEMA.with_metadata({_WANTED: ",".join(sorted(wanted))})
    if not path.exists() or _wanted(path) != schema.metadata[_WANTED]:
        archive = folder / url.rsplit("/", 1)[-1]
        client.save(url, archive)
        write_rows(path, schema, [asdict(holding) for holding in read_holdings(archive, end, wanted)])
        archive.unlink()
    return url, path


def _wanted(path: Path) -> bytes | None:
    """Return which shares the file of a quarter looked for."""
    return (pq.read_schema(path).metadata or {}).get(_WANTED)


@dataclass(frozen=True)
class Holding:
    """Shares of one security in one report.

    Attributes
    ----------
    cusip : str
        Identifier of the security.
    filed : date
        Day of the report.
    value : int
        Their value as the report gives it, in dollars or thousands of dollars.
    shares : int
        Their number.
    """

    cusip: str
    filed: date
    value: int
    shares: int


def read_holdings(path: Path, end: date, cusips: frozenset[str]) -> Iterator[Holding]:
    """Read the holdings of some shares from a file of the SEC, without options and debt.

    Parameters
    ----------
    path : Path
        The compressed file.
    end : date
        Only reports about this day count. A file also has late reports about older quarters.
    cusips : frozenset of str
        Identifiers of the shares.

    Yields
    ------
    Holding
        The holdings in their order.
    """
    with zipfile.ZipFile(path) as archive:
        filed = {
            row["ACCESSION_NUMBER"]: _day(row["FILING_DATE"])
            for row in _table(archive, _SUBMISSIONS)
            if _day(row["PERIODOFREPORT"]) == end
        }
        for row in _table(archive, _HOLDINGS):
            day = filed.get(row["ACCESSION_NUMBER"])
            is_ours = row["CUSIP"].strip().upper() in cusips
            if day is None or not is_ours or row["SSHPRNAMTTYPE"] != _SHARES or row["PUTCALL"]:
                continue
            value, shares = int(row["VALUE"] or 0), int(row["SSHPRNAMT"] or 0)
            if value > 0 and shares > 0:
                yield Holding(row["CUSIP"].strip().upper(), day, value, shares)


def _table(archive: zipfile.ZipFile, name: str) -> Iterator[dict[str, str]]:
    """Read a table line by line, because it can be larger than 300 MB."""
    entry = next((entry for entry in archive.namelist() if entry.rsplit("/", 1)[-1] == name), None)
    if entry is None:
        raise MarketError(f"{archive.filename} has no {name}")
    with archive.open(entry) as file:
        columns = file.readline().decode("utf-8").rstrip("\r\n").split("\t")
        for line in file:
            yield dict(zip(columns, line.decode("utf-8", "replace").rstrip("\r\n").split("\t"), strict=False))


def _day(text: str) -> date:
    return datetime.strptime(text, "%d-%b-%Y").date()


def quarter_prices(path: Path) -> dict[str, QuarterPrice]:
    """Calculate the price of each security from a file of `fetch_quarter`.

    Parameters
    ----------
    path : Path
        The file with our rows.

    Returns
    -------
    dict
        The prices by identifier. A security with few reports has none.
    """
    quotients: defaultdict[str, list[Decimal]] = defaultdict(list)
    for row in pq.read_table(path, schema=HOLDING_SCHEMA).to_pylist():
        value = Decimal(row["value"] * (1 if row["filed"] >= _WHOLE_DOLLARS else _THOUSAND))
        if value >= _SMALLEST_VALUE:
            quotients[row["cusip"]].append(value / row["shares"])
    return {
        cusip: QuarterPrice(median(values).quantize(_CENT), len(values))
        for cusip, values in quotients.items()
        if len(values) >= _FEWEST_REPORTS
    }
