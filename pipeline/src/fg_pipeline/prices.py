"""Joins the closing prices of each company in one file, and lists what a person must look at."""

import logging
import math
import tomllib
from collections import defaultdict
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass
from datetime import date, timedelta
from decimal import Decimal
from enum import StrEnum
from itertools import pairwise
from pathlib import Path

import pyarrow as pa

from fg_pipeline.companies import Company
from fg_pipeline.config import Config
from fg_pipeline.fails import ClosingPrice, closing_prices, fetch_files, read_rows
from fg_pipeline.holdings import fetch_quarter, find_files, quarter_ends, quarter_prices
from fg_pipeline.market import Market, MarketError
from fg_pipeline.rows import VALUE_DECIMALS, VALUE_DIGITS
from fg_pipeline.store import write_rows
from fg_pipeline.web import Client

PRICES = "prices.parquet"
SPLITS_FILE = Path(__file__).resolve().parents[3] / "data" / "splits.toml"

_log = logging.getLogger(__name__)
# A larger change between two prices can be a split that nobody wrote down, or a wrong price.
_LARGE_CHANGE = 0.4
# A quarter needs a price in this many trading days before its end.
_LAST_DAYS = 5
# A change that the next price takes back can be one wrong price.
_LARGE_REVERSAL = 0.15


class PriceSource(StrEnum):
    """Where a price comes from."""

    FAILS = "fails"
    HOLDINGS = "holdings"


@dataclass(frozen=True)
class Price:
    """A price of a share, as it was on its day.

    Attributes
    ----------
    ticker : str
        The listed class of shares.
    day : date
        The trading day.
    value : Decimal
        The price in US dollars.
    source : PriceSource
        Kind of file that has it.
    address : str
        Address of the file at the SEC.
    reported : date
        Day of the row in the file: the settlement day of a fails-to-deliver file, or the end of
        the quarter in the reports of funds.
    reports : int or None
        How many holdings of funds the price comes from. None for a fails-to-deliver file.
    """

    ticker: str
    day: date
    value: Decimal
    source: PriceSource
    address: str
    reported: date
    reports: int | None = None


PRICE_SCHEMA = pa.schema(
    [
        pa.field("ticker", pa.string(), nullable=False),
        pa.field("day", pa.date32(), nullable=False),
        pa.field("value", pa.decimal128(VALUE_DIGITS, VALUE_DECIMALS), nullable=False),
        pa.field("source", pa.string(), nullable=False),
        pa.field("address", pa.string(), nullable=False),
        pa.field("reported", pa.date32(), nullable=False),
        pa.field("reports", pa.int32()),
    ]
)


@dataclass(frozen=True)
class Split:
    """A share split of a company.

    Attributes
    ----------
    company : str
        The `id` of the company.
    day : date
        First trading day after the split.
    ratio : Decimal
        New shares for each old share.
    """

    company: str
    day: date
    ratio: Decimal


def load_splits(path: Path = SPLITS_FILE) -> list[Split]:
    """Read the share splits.

    Parameters
    ----------
    path : Path
        A TOML file with the shape of `data/splits.toml`.

    Returns
    -------
    list of Split
        The splits in the order of the file.
    """
    raw = tomllib.loads(path.read_text(encoding="utf-8"))
    return [
        Split(entry["company"], date.fromisoformat(entry["date"]), Decimal(entry["ratio"]))
        for entry in raw["split"]
    ]


def without_old_split_days(prices: Sequence[Price], splits: Sequence[Split]) -> list[Price]:
    """Leave out the price of the first day after a split when it is still for the old shares.

    On that day the files mostly have the price of an old share. The next price tells which one it is,
    or the price before when there is no next one yet.

    Parameters
    ----------
    prices : sequence of Price
        The prices of one ticker, oldest first.
    splits : sequence of Split
        The splits of its company.

    Returns
    -------
    list of Price
        The other prices.

    Raises
    ------
    MarketError
        If the prices before and after a split do not show it.
    """
    kept = list(prices)
    for split in splits:
        before = next((price for price in reversed(kept) if price.day < split.day), None)
        after = next((price for price in kept if price.day > split.day), None)
        if before is None:
            continue
        if after is None:
            # The newest price is on this day, so only the price before can tell.
            kept = [
                price
                for price in kept
                if price.day != split.day or _is_split(before.value, price.value, split.ratio)
            ]
            continue
        if not _is_split(before.value, after.value, split.ratio):
            raise MarketError(f"{after.ticker} does not show its split of {split.day}")
        kept = [
            price
            for price in kept
            if price.day != split.day or not _is_split(price.value, after.value, split.ratio)
        ]
    return kept


def _is_split(before: Decimal, after: Decimal, ratio: Decimal) -> bool:
    """Tell whether two prices are nearer to the ratio of a split than to no change."""
    change = math.log(before / after)
    return abs(change - math.log(ratio)) < abs(change)


def large_changes(prices: Sequence[Price], splits: Sequence[Split]) -> list[str]:
    """List the changes that a person must check. Such changes also happen, so no price is left out.

    Parameters
    ----------
    prices : sequence of Price
        The prices of one ticker, oldest first.
    splits : sequence of Split
        The splits of its company.

    Returns
    -------
    list of str
        One sentence for each change.
    """
    changes: list[tuple[Price, Price, float]] = []
    for old, new in pairwise(prices):
        ratio = math.prod(split.ratio for split in splits if old.day < split.day <= new.day)
        changes.append((old, new, float(new.value * ratio / old.value) - 1))
    notes = [
        f"{new.ticker}: {change:+.0%} from {old.value} on {old.day} to {new.value} on {new.day}"
        for old, new, change in changes
        if abs(change) > _LARGE_CHANGE
    ]
    for (_, middle, there), (_, _, back) in pairwise(changes):
        if there * back < 0 and min(abs(there), abs(back)) > _LARGE_REVERSAL:
            notes.append(
                f"{middle.ticker}: {there:+.0%} and then {back:+.0%} at {middle.value} on {middle.day}"
            )
    return notes


def describe(ticker: str, prices: Sequence[Price], splits: Sequence[Split]) -> str:
    """Return the number of prices of a ticker, its longest gap and its last day, as one line of a table.

    Parameters
    ----------
    ticker : str
        The listed class of shares.
    prices : sequence of Price
        Its prices, oldest first.
    splits : sequence of Split
        The splits of its company.

    Returns
    -------
    str
        The line.
    """
    if not prices:
        return f"{ticker}: no price"
    gap, since = max(((new.day - old.day).days, old.day) for old, new in pairwise(prices))
    shown = [f"{split.day} x{split.ratio}" for split in splits if split.day > prices[0].day]
    return (
        f"{ticker}: {len(prices)} prices, longest gap {gap} days from {since}, last {prices[-1].day}, "
        f"splits: {', '.join(shown) or 'none'}"
    )


def write_prices(
    config: Config, client: Client, market: Market, splits: Sequence[Split], companies: Sequence[Company]
) -> list[str]:
    """Download the price files and write the prices of each company.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for the SEC.
    market : Market
        The calendar and the identifiers of our shares.
    splits : sequence of Split
        The share splits.
    companies : sequence of Company
        The companies.

    Returns
    -------
    list of str
        One line about each ticker, and each change that a person must check.

    Raises
    ------
    MarketError
        If the files are not right, or if a company has no identifiers in `data/market.toml`.
    """
    files = fetch_files(config, client)
    _log.info("%d files with prices", len(files))
    rows = ((row, file.url) for file in files for row in read_rows(file.path, config.network.max_file_bytes))
    fails = [_from_fails(price) for price in closing_prices(rows, market)]
    found = by_ticker(fails)
    tickers = [ticker for company in companies for ticker in company.tickers]
    if unknown := set(tickers) - set(market.tickers.values()):
        raise MarketError(f"{sorted(unknown)} have no identifier in data/market.toml")
    from_fails = {ticker: found.get(ticker, []) for ticker in tickers}
    added, notes = fill_quarters(config, client, market, from_fails)
    for company in companies:
        own_splits = [split for split in splits if split.company == company.id]
        chosen: list[Price] = []
        for ticker in company.tickers:
            all_prices = sorted([*from_fails[ticker], *added.get(ticker, [])], key=lambda price: price.day)
            prices = without_old_split_days(all_prices, own_splits)
            notes.append(describe(ticker, prices, own_splits))
            notes.extend(
                f"{price.ticker}: {price.value} on {price.day} is for an old share, so it is left out"
                for price in all_prices
                if price not in prices
            )
            notes.extend(large_changes(prices, own_splits))
            chosen.extend(prices)
        write_rows(
            config.data_dir / "companies" / company.id / PRICES,
            PRICE_SCHEMA,
            [vars(price) for price in chosen],
        )
    return notes


def _from_fails(price: ClosingPrice) -> Price:
    return Price(price.ticker, price.day, price.value, PriceSource.FAILS, price.url, price.settled)


def by_ticker(prices: Iterable[Price]) -> dict[str, list[Price]]:
    """Group prices by their ticker.

    Parameters
    ----------
    prices : iterable of Price
        The prices.

    Returns
    -------
    dict
        The prices of each ticker, in the same order.
    """
    groups: defaultdict[str, list[Price]] = defaultdict(list)
    for price in prices:
        groups[price.ticker].append(price)
    return dict(groups)


def fill_quarters(
    config: Config, client: Client, market: Market, prices: Mapping[str, Sequence[Price]]
) -> tuple[dict[str, list[Price]], list[str]]:
    """Find a price for each end of a quarter that has none in its last trading days.

    The reports of funds are large, so only the quarters with such a gap are read. For the other shares,
    the same reports check the prices that we have.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for the SEC.
    market : Market
        The calendar and the identifiers of our shares.
    prices : mapping
        The prices of each ticker from the fails-to-deliver files, oldest first.

    Returns
    -------
    tuple
        The new prices of each ticker, and what a person must know.
    """
    days = [price.day for found in prices.values() for price in found]
    if not days:
        return {}, []
    files = find_files(config, client)
    added: list[Price] = []
    notes: list[str] = []
    compared = 0
    known = {ticker: {price.day: price for price in found} for ticker, found in prices.items()}
    for end in quarter_ends(min(days) + timedelta(days=1), max(days)):
        last_days = market.calendar.last_days(end, _LAST_DAYS)
        missing = {ticker for ticker, found in known.items() if not found.keys() & set(last_days)}
        if not missing:
            continue
        quarter = fetch_quarter(config, client, files, end, market.tickers)
        if quarter is None:
            notes.append(f"{end}: no price for {', '.join(sorted(missing))}, and no reports of funds yet")
            continue
        url, path = quarter
        _log.info("%s: %s from the reports of funds", end, ", ".join(sorted(missing)))
        for cusip, median in quarter_prices(path).items():
            ticker = market.tickers[cusip]
            price = Price(ticker, last_days[0], median.value, PriceSource.HOLDINGS, url, end, median.reports)
            if ticker in missing:
                added.append(price)
                missing.remove(ticker)
            elif own := known.get(ticker, {}).get(price.day):
                compared += 1
                if own.value != price.value:
                    notes.append(f"{ticker}: {own.value} on {own.day}, but {price.value} from funds")
        notes.extend(f"{ticker}: no price for the quarter until {end}" for ticker in sorted(missing))
    notes.append(f"{len(added)} prices from the reports of funds, {compared} others compared")
    return by_ticker(added), notes
