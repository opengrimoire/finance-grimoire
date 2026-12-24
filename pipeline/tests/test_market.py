from datetime import date, timedelta
from pathlib import Path

import pytest

from fg_pipeline.market import MarketError, TradingCalendar, load_market, usual_holidays


# From the holiday calendars that the New York Stock Exchange published.
@pytest.mark.parametrize(
    ("year", "days"),
    [
        (2016, "01-01 01-18 02-15 03-25 05-30 07-04 09-05 11-24 12-26"),
        (2020, "01-01 01-20 02-17 04-10 05-25 07-03 09-07 11-26 12-25"),
        (2021, "01-01 01-18 02-15 04-02 05-31 07-05 09-06 11-25 12-24"),
        (2022, "01-17 02-21 04-15 05-30 06-20 07-04 09-05 11-24 12-26"),
        (2026, "01-01 01-19 02-16 04-03 05-25 06-19 07-03 09-07 11-26 12-25"),
    ],
)
def test_the_usual_holidays(year: int, days: str) -> None:
    assert sorted(day.strftime("%m-%d") for day in usual_holidays(year)) == days.split()


def test_the_day_before_skips_weekends_holidays_and_special_closures() -> None:
    calendar = TradingCalendar([date(2018, 12, 5)])
    assert calendar.before(date(2018, 12, 6)) == date(2018, 12, 4)
    assert calendar.before(date(2026, 4, 6)) == date(2026, 4, 2)
    assert calendar.until(date(2021, 12, 31)) == date(2021, 12, 31)
    assert calendar.last_days(date(2024, 3, 31), 3) == [date(2024, 3, day) for day in (28, 27, 26)]


def test_the_file_has_every_ticker_and_no_identifier_twice(tmp_path: Path) -> None:
    market = load_market()
    assert market.tickers["30231G102"] == market.tickers["30233Q108"] == "XOM"
    assert not market.calendar.is_open(date(2025, 1, 9))
    assert market.calendar.is_open(date(2025, 1, 9) + timedelta(days=1))
    path = tmp_path / "market.toml"
    path.write_text(
        'closure = []\nplaceholder = []\nsecurity = [{ ticker = "A", cusips = ["1", "1"] }]', encoding="utf-8"
    )
    with pytest.raises(MarketError, match="twice"):
        load_market(path)
