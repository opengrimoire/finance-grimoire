import io
import zipfile
from collections.abc import Callable
from datetime import date
from decimal import Decimal
from pathlib import Path

import pytest

from conftest import FakeClient
from fg_pipeline.config import Config
from fg_pipeline.holdings import Holding, find_files, quarter_ends, read_holdings
from fg_pipeline.market import Market, MarketError, TradingCalendar
from fg_pipeline.prices import Price, PriceSource, fill_quarters

END = date(2022, 12, 31)
LAST_DAY = date(2022, 12, 30)
FILE = "2023q1_form13f.zip"
MARKET = Market(TradingCalendar([]), {"OLD": "ACME", "NEW": "ACME", "ZZZ": "OTHER"}, frozenset())

Maker = Callable[[dict[str, bytes]], FakeClient]


def zipped(*holdings: str) -> bytes:
    """Make a file of the SEC. Report d is a late one for an older quarter."""
    submissions = [
        "ACCESSION_NUMBER\tFILING_DATE\tSUBMISSIONTYPE\tCIK\tPERIODOFREPORT",
        "a\t02-JAN-2023\t13F-HR\t1\t31-DEC-2022",
        "b\t03-JAN-2023\t13F-HR\t2\t31-DEC-2022",
        "d\t14-FEB-2023\t13F-HR/A\t4\t30-SEP-2022",
    ]
    header = "ACCESSION_NUMBER\tCUSIP\tVALUE\tSSHPRNAMT\tSSHPRNAMTTYPE\tPUTCALL"
    content = io.BytesIO()
    with zipfile.ZipFile(content, "w") as archive:
        archive.writestr("SUBMISSION.tsv", "\n".join([*submissions, ""]))
        archive.writestr("INFOTABLE.tsv", "\n".join([header, *holdings, ""]))
    return content.getvalue()


def many(cusip: str, thousands: int, dollars: int, shares: int) -> list[str]:
    """Return enough holdings for a price, before and after the change to whole dollars."""
    before = [f"a\t{cusip}\t{thousands}\t{shares}\tSH\t"] * 30
    return [*before, *[f"b\t{cusip}\t{dollars}\t{shares}\tSH\t"] * 30]


def page(config: Config, *names: str) -> dict[str, bytes]:
    links = "".join(f'<a href="/files/x/{name}_form13f.zip">file</a>' for name in names)
    return {config.holdings_url.rsplit("/", 1)[-1]: links.encode()}


def known(ticker: str, day: date, value: str) -> Price:
    return Price(ticker, day, Decimal(value), PriceSource.FAILS, "", day)


def test_the_files_have_their_days_in_the_name(config: Config, fake_client: Maker) -> None:
    client = fake_client(page(config, "2022q2", "01dec2024-28feb2025"))
    assert [found[:2] for found in find_files(config, client)] == [
        (date(2022, 4, 1), date(2022, 6, 30)),
        (date(2024, 12, 1), date(2025, 2, 28)),
    ]
    with pytest.raises(MarketError, match="does not say"):
        find_files(config, fake_client(page(config, "newest")))


def test_quarter_ends_include_both_days() -> None:
    assert quarter_ends(date(2023, 12, 31), date(2024, 6, 30)) == [
        date(2023, 12, 31),
        date(2024, 3, 31),
        date(2024, 6, 30),
    ]


def test_options_debt_late_reports_and_other_securities_do_not_count(tmp_path: Path) -> None:
    path = tmp_path / FILE
    path.write_bytes(
        zipped(
            "a\told\t1200\t10000\tSH\t",
            "a\tOLD\t1200\t10000\tSH\tCall",
            "a\tOLD\t1200\t10000\tPRN\t",
            "a\tELSE\t1200\t10000\tSH\t",
            "a\tOLD\t0\t10000\tSH\t",
            "d\tOLD\t1200\t10000\tSH\t",
        )
    )
    holdings = list(read_holdings(path, END, frozenset({"OLD"})))
    assert holdings == [Holding("OLD", date(2023, 1, 2), 1200, 10000)]


def test_a_gap_at_the_end_of_a_quarter_gets_the_median_of_the_reports(
    config: Config, fake_client: Maker
) -> None:
    rows = [
        *many("NEW", 1200, 1_200_000, 10_000),
        "b\tNEW\t9000000\t1\tSH\t",
        *many("ZZZ", 5000, 5_000_000, 100_000),
    ]
    client = fake_client({**page(config, "2022q4", "2023q1"), FILE: zipped(*rows)})
    prices = {
        "ACME": [known("ACME", date(2022, 12, 1), "110"), known("ACME", date(2023, 1, 9), "121")],
        "OTHER": [known("OTHER", LAST_DAY, "50.10")],
    }
    added, notes = fill_quarters(config, client, MARKET, prices)
    (price,) = added["ACME"]
    assert (price.day, price.value, price.source, price.reported, price.reports) == (
        LAST_DAY,
        Decimal("120.00"),
        PriceSource.HOLDINGS,
        END,
        61,
    )
    assert price.address.endswith(FILE)
    assert notes == [
        "OTHER: 50.10 on 2022-12-30, but 50.00 from funds",
        "1 prices from the reports of funds, 1 others compared",
    ]

    assert not list(config.data_dir.rglob("*.zip"))
    fill_quarters(config, client, MARKET, prices)
    assert client.asked.count(FILE) == 1
    fill_quarters(
        config, client, Market(MARKET.calendar, {"NEW": "ACME"}, frozenset()), {"ACME": prices["ACME"]}
    )
    assert client.asked.count(FILE) == 2, "other shares need the file again"


def test_few_reports_give_no_price(config: Config, fake_client: Maker) -> None:
    rows = many("NEW", 1200, 1_200_000, 10_000)[:49]
    client = fake_client({**page(config, "2023q1"), FILE: zipped(*rows)})
    prices = {"ACME": [known("ACME", date(2022, 12, 1), "110"), known("ACME", date(2023, 1, 9), "121")]}
    added, notes = fill_quarters(config, client, MARKET, prices)
    assert added == {}
    assert "ACME: no price for the quarter until 2022-12-31" in notes


def test_a_quarter_without_a_file_yet_is_listed(config: Config, fake_client: Maker) -> None:
    prices = {"ACME": [known("ACME", date(2022, 12, 1), "110"), known("ACME", date(2023, 1, 9), "121")]}
    added, notes = fill_quarters(config, fake_client(page(config, "2022q4")), MARKET, prices)
    assert added == {}
    assert notes[0] == "2022-12-31: no price for ACME, and no reports of funds yet"
