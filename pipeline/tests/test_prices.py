import tomllib
from datetime import date, timedelta
from decimal import Decimal

import pytest

from fg_pipeline.companies import COMPANIES_FILE, load_companies
from fg_pipeline.market import MarketError, load_market
from fg_pipeline.prices import (
    Price,
    PriceSource,
    Split,
    describe,
    large_changes,
    load_splits,
    without_old_split_days,
)

FIRST = date(2024, 6, 6)
SPLIT = Split("acme", date(2024, 6, 10), Decimal(10))


def prices(*values: str | None) -> list[Price]:
    """One price for each day from 2024-06-06. None is a day without a price."""
    days = (FIRST + timedelta(days=number) for number in range(len(values)))
    return [
        Price("ACME", day, Decimal(value), PriceSource.FAILS, "", day)
        for day, value in zip(days, values, strict=True)
        if value is not None
    ]


def test_the_price_of_an_old_share_on_the_day_of_the_split_is_left_out() -> None:
    old = prices("1200", "1210", None, None, "1190", "121")
    assert [price.value for price in without_old_split_days(old, [SPLIT])] == [1200, 1210, 121]
    right = prices("1200", "1210", None, None, "119", "121")
    assert without_old_split_days(right, [SPLIT]) == right
    # Without a later price, the price before tells which share it is.
    assert without_old_split_days(old[:-1], [SPLIT]) == old[:-2]
    assert without_old_split_days(right[:-1], [SPLIT]) == right[:-1]


def test_a_split_that_the_prices_do_not_show_stops_the_build() -> None:
    with pytest.raises(MarketError, match="does not show its split"):
        without_old_split_days(prices("120", None, None, None, None, "121"), [SPLIT])


def test_a_split_is_no_change_but_a_real_fall_is_listed() -> None:
    assert large_changes(prices("1200", None, None, None, "119", "121"), [SPLIT]) == []
    assert large_changes(prices("100", "55"), []) == ["ACME: -45% from 100 on 2024-06-06 to 55 on 2024-06-07"]
    assert large_changes(prices("100", "130", "100"), []) == ["ACME: +30% and then -23% at 130 on 2024-06-07"]


def test_the_table_has_the_longest_gap() -> None:
    line = describe("ACME", prices("10", None, None, "11", "12"), [SPLIT])
    assert line == (
        "ACME: 3 prices, longest gap 3 days from 2024-06-06, last 2024-06-10, splits: 2024-06-10 x10"
    )


def test_every_listed_share_has_an_identifier_and_every_split_a_company() -> None:
    companies = load_companies()
    tickers = {ticker for company in companies.values() for ticker in company.tickers}
    assert tickers == set(load_market().tickers.values())
    # The list also has companies of other countries, and a split can be of one of them.
    listed = {item["id"] for item in tomllib.loads(COMPANIES_FILE.read_text(encoding="utf-8"))["company"]}
    assert {split.company for split in load_splits()} <= listed
