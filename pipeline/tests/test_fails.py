import io
import zipfile
from collections.abc import Callable
from datetime import date
from decimal import Decimal
from pathlib import Path

import pytest

from conftest import FakeClient
from fg_pipeline.config import Config
from fg_pipeline.fails import FailsRow, closing_prices, fetch_files, read_rows
from fg_pipeline.market import Market, MarketError, TradingCalendar

HEADER = "SETTLEMENT DATE|CUSIP|SYMBOL|QUANTITY (FAILS)|DESCRIPTION|PRICE"
MARKET = Market(TradingCalendar([date(2018, 12, 5)]), {"OLD": "ACME", "NEW": "ACME"}, frozenset({"ACMEZZZ"}))
LARGEST = 10**6


def zipped(*rows: str, count: int | None = None, shares: int = 0) -> bytes:
    count = len(rows) if count is None else count
    trailer = [f"Trailer record count {count}", f"Trailer total quantity of shares {shares}"]
    content = io.BytesIO()
    with zipfile.ZipFile(content, "w") as archive:
        archive.writestr("fails.txt", "\r\n".join([HEADER, *rows, *trailer, ""]).encode("latin-1"))
    return content.getvalue()


def read(tmp_path: Path, content: bytes, largest: int = LARGEST) -> list[FailsRow]:
    path = tmp_path / "fails.zip"
    path.write_bytes(content)
    return list(read_rows(path, largest))


def test_a_row_keeps_its_price_when_the_description_has_the_separator(tmp_path: Path) -> None:
    rows = read(
        tmp_path,
        zipped("20240105|OLD|ACME|5|ACMÉ | CO|10.25", "20240105|X|XX|7|OTHER|.", shares=12),
    )
    assert rows == [
        FailsRow(date(2024, 1, 5), "OLD", "ACME", Decimal("10.25")),
        FailsRow(date(2024, 1, 5), "X", "XX", None),
    ]


@pytest.mark.parametrize("price", ["0.00", "-1", "NaN", "Infinity", ""])
def test_a_price_that_is_not_one_is_missing(tmp_path: Path, price: str) -> None:
    (row,) = read(tmp_path, zipped(f"20240105|OLD|ACME|5|ACME|{price}", shares=5))
    assert row.price is None


def test_a_file_must_agree_with_its_totals_and_have_a_normal_size(tmp_path: Path) -> None:
    row = "20240105|OLD|ACME|5|ACME|1"
    for content in (zipped(row, count=2, shares=5), zipped(row, shares=4)):
        with pytest.raises(MarketError, match="states"):
            read(tmp_path, content)
    with pytest.raises(MarketError, match="size"):
        read(tmp_path, zipped(row, shares=5), largest=10)


def row(settled: str, price: str, cusip: str = "OLD", symbol: str = "ACME") -> tuple[FailsRow, str]:
    return FailsRow(date.fromisoformat(settled), cusip, symbol, Decimal(price)), "url"


def test_a_price_belongs_to_the_trading_day_before_through_a_new_identifier() -> None:
    prices = closing_prices(
        [
            row("2018-12-04", "9"),
            row("2018-12-05", "10"),
            row("2018-12-06", "10"),
            row("2018-12-06", "0.01", "NEW", "ACMEZZZ"),
            row("2018-12-10", "11", "NEW"),
        ],
        MARKET,
    )
    assert [(price.day.isoformat(), str(price.value)) for price in prices] == [
        ("2018-12-03", "9"),
        ("2018-12-04", "10"),
        ("2018-12-07", "11"),
    ]
    assert prices[1].settled == date(2018, 12, 5)


@pytest.mark.parametrize("entry", [row("2024-01-05", "1", "OTHER"), row("2024-01-05", "1", "OLD", "ACMX")])
def test_a_new_identifier_or_symbol_stops_the_build(entry: tuple[FailsRow, str]) -> None:
    with pytest.raises(MarketError, match="which is new"):
        closing_prices([entry], MARKET)


def test_equal_prices_on_two_days_show_a_day_without_trading() -> None:
    with pytest.raises(MarketError, match="closed"):
        closing_prices([row("2024-01-04", "10"), row("2024-01-05", "10")], MARKET)


def test_only_the_files_that_are_missing_are_downloaded(
    config: Config, fake_client: Callable[[dict[str, bytes]], FakeClient]
) -> None:
    links = ["a/cnsfails201512b.zip", "a/cnsfails201601a.zip", "b/cnsfails201601b_0.zip"]
    page = "".join(f'<a href="/files/{link}">' for link in links).encode()
    name = config.fails_url.rsplit("/", 1)[-1]
    client = fake_client({name: page, "cnsfails201601a.zip": b"1", "cnsfails201601b_0.zip": b"2"})
    files = fetch_files(config, client)
    assert [file.half for file in files] == ["201601a", "201601b"]
    assert files[1].url == "https://www.sec.gov/files/b/cnsfails201601b_0.zip"
    fetch_files(config, client)
    assert client.asked == [name, "cnsfails201601a.zip", "cnsfails201601b_0.zip", name]
    client.answers[name] = page.replace(b"cnsfails201601b_0", b"cnsfails201602a")
    with pytest.raises(MarketError, match="exactly once"):
        fetch_files(config, client)
