"""Reads closing prices from the fails-to-deliver files of the SEC.

Each row of these files has the closing price of the trading day before its settlement day.
"""

import re
import zipfile
from collections import defaultdict
from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from datetime import date
from decimal import Decimal, InvalidOperation
from itertools import groupby
from pathlib import Path
from urllib.parse import urljoin

from fg_pipeline.config import Config
from fg_pipeline.market import Market, MarketError
from fg_pipeline.web import Client

FIRST_FILE = "201601a"

_LINK = re.compile(r'href="([^"]*/cnsfails(20\d{4}[ab])(?:_\d+)?\.zip)"')
_COLUMNS = ["SETTLEMENT DATE", "CUSIP", "SYMBOL", "QUANTITY (FAILS)", "DESCRIPTION", "PRICE"]
_TRAILER = "Trailer "
_ROWS, _SHARES = "record count", "total quantity of shares"
# On a usual day at most 17% of all securities close at the price of the day before.
_SAME_PRICES = 0.5


@dataclass(frozen=True)
class FailsFile:
    """One file of the SEC, for half a month.

    Attributes
    ----------
    half : str
        Its half of a month, for example `202401a`.
    url : str
        Its address.
    path : Path
        Its place on this machine.
    """

    half: str
    url: str
    path: Path


@dataclass(frozen=True)
class FailsRow:
    """One row of a file.

    Attributes
    ----------
    settled : date
        The settlement day.
    cusip : str
        Identifier of the security.
    symbol : str
        Its ticker on that day.
    price : Decimal or None
        Closing price of the trading day before. None if the file has no valid one.
    """

    settled: date
    cusip: str
    symbol: str
    price: Decimal | None


@dataclass(frozen=True)
class ClosingPrice:
    """A closing price of one of our shares, with the row that gives it.

    Attributes
    ----------
    ticker : str
        The listed class of shares.
    day : date
        The trading day.
    value : Decimal
        The price in US dollars, as it was on that day.
    settled : date
        The settlement day of the row.
    url : str
        Address of the file.
    """

    ticker: str
    day: date
    value: Decimal
    settled: date
    url: str


def fetch_files(config: Config, client: Client) -> list[FailsFile]:
    """Download the files that are not on this machine yet.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for the SEC.

    Returns
    -------
    list of FailsFile
        All files since the first one that we use, in order.

    Raises
    ------
    MarketError
        If half a month is missing or appears twice.
    """
    page = client.get(config.fails_url).decode("utf-8")
    links = [(half, urljoin(config.fails_url, link)) for link, half in _LINK.findall(page)]
    found = sorted({(half, url) for half, url in links if half >= FIRST_FILE})
    halves = [half for half, _ in found]
    if not halves or halves != _halves_until(halves[-1]):
        raise MarketError("the page of the SEC does not have each half of a month exactly once")
    folder = config.data_dir / "sec" / "fails"
    files = [FailsFile(half, url, folder / url.rsplit("/", 1)[-1]) for half, url in found]
    for file in files:
        if not file.path.exists():
            client.save(file.url, file.path)
    return files


def _halves_until(last: str) -> list[str]:
    halves = [FIRST_FILE]
    while halves[-1] < last:
        year, month, half = int(halves[-1][:4]), int(halves[-1][4:6]), halves[-1][6]
        if half == "a":
            halves.append(f"{year}{month:02}b")
        else:
            halves.append(f"{year + month // 12}{month % 12 + 1:02}a")
    return halves


def read_rows(path: Path, largest: int) -> Iterator[FailsRow]:
    """Read one file and check it against its own totals.

    Parameters
    ----------
    path : Path
        The compressed file.
    largest : int
        The largest content that is accepted, in bytes.

    Yields
    ------
    FailsRow
        The rows in their order.

    Raises
    ------
    MarketError
        If the file has another shape, or if its totals do not agree with its rows.
    """
    with zipfile.ZipFile(path) as archive:
        entries = archive.infolist()
        if len(entries) != 1 or entries[0].file_size > largest:
            raise MarketError(f"{path.name} does not have one file of a normal size")
        lines = archive.read(entries[0]).decode("latin-1").splitlines()
    if not lines or lines[0].split("|") != _COLUMNS:
        raise MarketError(f"{path.name} has other columns")
    totals = {_ROWS: 0, _SHARES: 0}
    stated: dict[str, int] = {}
    for line in lines[1:]:
        if line.startswith(_TRAILER):
            name, _, number = line.removeprefix(_TRAILER).rpartition(" ")
            stated[name] = int(number)
        elif line:
            # A description can have the separator, so the price is read from the right.
            settled, cusip, symbol, shares, *_, price = line.split("|")
            totals[_ROWS] += 1
            totals[_SHARES] += int(shares)
            yield FailsRow(date.fromisoformat(settled), cusip, symbol, _price(price))
    if stated != totals:
        raise MarketError(f"{path.name} states {stated}, but its rows give {totals}")


def _price(text: str) -> Decimal | None:
    try:
        price = Decimal(text)
    except InvalidOperation:
        return None
    return price if price.is_finite() and price > 0 else None


def closing_prices(rows: Iterable[tuple[FailsRow, str]], market: Market) -> list[ClosingPrice]:
    """Choose the prices of our shares and find their trading days.

    A day without trading that the calendar does not know would move every price to a wrong day. On the
    settlement day after it, nearly all securities have the same price again, so this is checked too.

    Parameters
    ----------
    rows : iterable of tuple
        All rows of all files in their order, each one with the address of its file.
    market : Market
        The calendar and the identifiers of our shares.

    Returns
    -------
    list of ClosingPrice
        One price for each share and trading day.

    Raises
    ------
    MarketError
        If the calendar misses a day without trading, if an identifier or a symbol is new, or
        if two rows do not agree.
    """
    known = set(market.tickers.values())
    prices: dict[tuple[str, date], ClosingPrice] = {}
    before: dict[str, Decimal] = {}
    last_day: date | None = None
    for settled, day_rows in groupby(rows, key=lambda entry: entry[0].settled):
        day = market.calendar.before(settled)
        now: dict[str, Decimal] = {}
        for row, url in day_rows:
            ticker = market.tickers.get(row.cusip)
            if row.symbol != ticker and (row.symbol in known or ticker is not None):
                if row.symbol in market.placeholders:
                    continue
                raise MarketError(f"{row.symbol} has the identifier {row.cusip} on {settled}, which is new")
            if row.price is None:
                continue
            now[row.cusip] = row.price
            if ticker is not None:
                price = ClosingPrice(ticker, day, row.price, settled, url)
                first = prices.setdefault((ticker, day), price)
                if first.value != price.value:
                    raise MarketError(f"{ticker} has two prices on {day}: {first.value} and {price.value}")
        if last_day is not None:
            _check_day(day, last_day, now, before)
        last_day, before = day, now
    return sorted(prices.values(), key=lambda price: (price.ticker, price.day))


def _check_day(day: date, last_day: date, now: dict[str, Decimal], before: dict[str, Decimal]) -> None:
    """Compare the prices of two settlement days with what the calendar says about them."""
    if day < last_day:
        raise MarketError(f"the rows are not in the order of their days at {day}")
    both = now.keys() & before.keys()
    same = sum(now[cusip] == before[cusip] for cusip in both)
    if both and (same > len(both) * _SAME_PRICES) != (day == last_day):
        raise MarketError(
            f"{same} of {len(both)} securities have the same price on {last_day} and {day}. "
            "Check whether the exchanges were closed, and correct data/market.toml."
        )


def by_ticker(prices: Iterable[ClosingPrice]) -> dict[str, list[ClosingPrice]]:
    """Group prices by their ticker.

    Parameters
    ----------
    prices : iterable of ClosingPrice
        The prices.

    Returns
    -------
    dict
        The prices of each ticker, in the same order.
    """
    groups: defaultdict[str, list[ClosingPrice]] = defaultdict(list)
    for price in prices:
        groups[price.ticker].append(price)
    return dict(groups)
