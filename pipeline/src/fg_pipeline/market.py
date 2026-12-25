"""The days on which the New York exchanges are open, and the identifiers of the shares.

Both come from `data/market.toml` and from the usual holidays of the exchanges.
"""

import tomllib
from collections.abc import Iterable
from dataclasses import dataclass
from datetime import date, timedelta
from functools import cache
from pathlib import Path

MARKET_FILE = Path(__file__).resolve().parents[3] / "data" / "market.toml"

_DAY = timedelta(days=1)
_MONDAY, _THURSDAY, _SATURDAY, _SUNDAY = 0, 3, 5, 6
_FIRST_JUNETEENTH = 2022


class MarketError(Exception):
    """The file about the market is wrong, or the prices do not agree with it."""


class TradingCalendar:
    """Tells on which days the New York exchanges are open.

    Parameters
    ----------
    closures : iterable of date
        Days without trading that are not usual holidays.
    """

    def __init__(self, closures: Iterable[date]) -> None:
        self._closures = frozenset(closures)

    def is_open(self, day: date) -> bool:
        """Tell whether there was trading on a day.

        Parameters
        ----------
        day : date
            The day.

        Returns
        -------
        bool
            True on a trading day, also when the exchanges closed early.
        """
        return day.weekday() < _SATURDAY and day not in self._closures and day not in usual_holidays(day.year)

    def before(self, day: date) -> date:
        """Return the last trading day before a day.

        Parameters
        ----------
        day : date
            The day.

        Returns
        -------
        date
            The trading day.
        """
        return self.until(day - _DAY)

    def until(self, day: date) -> date:
        """Return the last trading day that is not after a day.

        Parameters
        ----------
        day : date
            The day.

        Returns
        -------
        date
            The same day, or the trading day before it.
        """
        while not self.is_open(day):
            day -= _DAY
        return day

    def last_days(self, day: date, count: int) -> list[date]:
        """Return the last trading days that are not after a day.

        Parameters
        ----------
        day : date
            The day.
        count : int
            How many days.

        Returns
        -------
        list of date
            The trading days, the newest first.
        """
        days = [self.until(day)]
        while len(days) < count:
            days.append(self.before(days[-1]))
        return days


@dataclass(frozen=True)
class Market:
    """What `data/market.toml` says.

    Attributes
    ----------
    calendar : TradingCalendar
        The trading days.
    tickers : dict
        The ticker of each identifier (CUSIP).
    placeholders : frozenset of str
        Symbols whose rows do not have a closing price.
    """

    calendar: TradingCalendar
    tickers: dict[str, str]
    placeholders: frozenset[str]


def load_market(path: Path = MARKET_FILE) -> Market:
    """Read the identifiers of the shares and the days without trading.

    Parameters
    ----------
    path : Path
        A TOML file with the shape of `data/market.toml`.

    Returns
    -------
    Market
        The content.

    Raises
    ------
    MarketError
        If an identifier appears twice.
    """
    raw = tomllib.loads(path.read_text(encoding="utf-8"))
    tickers: dict[str, str] = {}
    for security in raw["security"]:
        for cusip in security["cusips"]:
            if cusip in tickers:
                raise MarketError(f"the identifier {cusip} appears twice")
            tickers[cusip] = security["ticker"]
    closures = (date.fromisoformat(closure["date"]) for closure in raw["closure"])
    placeholders = frozenset(entry["symbol"] for entry in raw["placeholder"])
    return Market(TradingCalendar(closures), tickers, placeholders)


@cache
def usual_holidays(year: int) -> frozenset[date]:
    """Return the days of a year on which the New York exchanges are closed by their rules.

    Parameters
    ----------
    year : int
        The year.

    Returns
    -------
    frozenset of date
        The holidays, on the day on which the exchanges observe them.
    """
    holidays = {
        _nth(year, 1, _MONDAY, 3),
        _nth(year, 2, _MONDAY, 3),
        _easter(year) - timedelta(days=2),
        _nth(year, 6, _MONDAY, 1) - timedelta(days=7),
        _observed(date(year, 7, 4)),
        _nth(year, 9, _MONDAY, 1),
        _nth(year, 11, _THURSDAY, 4),
        _observed(date(year, 12, 25)),
    }
    new_year = date(year, 1, 1)
    # The exchanges stay open on the last day of a year, so a New Year on a Saturday has no free Friday.
    if new_year.weekday() != _SATURDAY:
        holidays.add(_observed(new_year))
    if year >= _FIRST_JUNETEENTH:
        holidays.add(_observed(date(year, 6, 19)))
    return frozenset(holidays)


def _observed(day: date) -> date:
    """Move a holiday of the weekend to the Friday before or to the Monday after."""
    return day + timedelta(days={_SATURDAY: -1, _SUNDAY: 1}.get(day.weekday(), 0))


def _nth(year: int, month: int, weekday: int, count: int) -> date:
    first = date(year, month, 1)
    return first + timedelta(days=(weekday - first.weekday()) % 7 + 7 * (count - 1))


def _easter(year: int) -> date:
    """Return Easter Sunday, with the anonymous algorithm for the Gregorian calendar."""
    golden = year % 19
    century, rest = divmod(year, 100)
    leaps, century_rest = divmod(century, 4)
    moon = (19 * golden + century - leaps - (century - (century + 8) // 25 + 1) // 3 + 15) % 30
    year_leaps, year_rest = divmod(rest, 4)
    week = (32 + 2 * century_rest + 2 * year_leaps - moon - year_rest) % 7
    late = (golden + 11 * moon + 22 * week) // 451
    month, day = divmod(moon + week - 7 * late + 114, 31)
    return date(year, month, day + 1)
