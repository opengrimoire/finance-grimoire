import re
import shutil
from collections import Counter
from collections.abc import Callable
from datetime import date
from decimal import Decimal
from pathlib import Path
from types import SimpleNamespace

import pytest

from conftest import FIXTURES, FakeClient
from fg_pipeline.config import Config, load_config
from fg_pipeline.edgar import Archive, Filing, StoredFile
from fg_pipeline.extract import report_files
from fg_pipeline.facts import read_inline, standard_of, statement_tables
from fg_pipeline.report import ReportError, number_from_words, open_report
from fg_pipeline.rows import Fact, Line, PlaceKind, Statement, exact_decimal
from fg_pipeline.statements import classify, read_lines
from fg_pipeline.web import Client

SMALL = FIXTURES / "report" / "small-20260926.htm"
APPLE_2026 = Filing(
    320193, "0000320193-26-000026", "10-K", "2026-11-03", "2026-09-26", "aapl-20260926.htm", True
)
type MakeClient = Callable[[dict[str, bytes]], FakeClient]


def read(config: Config, client: Client, path: Path) -> tuple[list[Fact], list[Line]]:
    with open_report(config, client, [path]) as report:
        lines = read_lines(report)
        assert standard_of(report) == "us-gaap"
        return read_inline(report, "0000000001-26-000001", lines), lines


def test_every_marked_element_becomes_a_row(config: Config, fake_client: MakeClient) -> None:
    client = fake_client({})
    facts, _ = read(config, client, SMALL)
    marked = re.findall(r"<ix:non(?:Fraction|Numeric) id=\"([^\"]+)", SMALL.read_text())
    assert [fact.place.anchor for fact in facts if fact.place.anchor] == [
        name for name in marked if name != "f-1"
    ]
    assert len(facts) == len(marked)
    assert client.asked == [], "the small report needs no download"


def test_numbers_are_exact(config: Config, fake_client: MakeClient) -> None:
    facts, _ = read(config, fake_client({}), SMALL)
    values = {fact.place.anchor: fact.value for fact in facts}
    assert values["f-2"] == Decimal("478800000000")
    assert values["f-3"] == 1, "a number in words"
    assert values["f-8"] == 0, "a dash that the company marks as zero"
    assert values["f-9"] is None, "a number without a value"
    assert values["f-11"] == Decimal("-321000000"), "the sign is an attribute"
    assert values["f-16"] == Decimal("9.01")
    assert values["f-19"] == values["f-20"] == 12_000_000, "two tags on one number"


def test_a_row_has_its_period_unit_and_place(config: Config, fake_client: MakeClient) -> None:
    facts, _ = read(config, fake_client({}), SMALL)
    by_anchor = {fact.place.anchor: fact for fact in facts}
    sales = by_anchor["f-4"]
    assert (sales.period_start, sales.period_end) == (date(2025, 9, 28), date(2026, 9, 26))
    assert (sales.unit, sales.decimals, sales.scale, sales.statement) == ("USD", -6, 6, Statement.INCOME)
    assert (by_anchor["f-16"].unit, by_anchor["f-16"].scale) == ("USD/shares", 0)
    assert (by_anchor["f-21"].period_start, by_anchor["f-21"].period_end) == (None, date(2026, 9, 26))
    assert by_anchor["f-2"].statement is None, "the same number in the text is outside the statement"


def test_a_hidden_fact_has_no_visible_place(config: Config, fake_client: MakeClient) -> None:
    facts, _ = read(config, fake_client({}), SMALL)
    assert [(fact.tag, fact.text, fact.place.kind) for fact in facts if fact.place.anchor is None] == [
        ("DocumentFiscalPeriodFocus", "FY", PlaceKind.STATEMENT)
    ]


def test_statement_lines_keep_the_order_and_labels(config: Config, fake_client: MakeClient) -> None:
    _, lines = read(config, fake_client({}), SMALL)
    assert [(line.position, line.depth, line.label, line.heading, line.negated) for line in lines] == [
        (0, 0, "Income Statement [Abstract]", True, False),
        (1, 1, "Net sales", False, False),
        (2, 1, "Cost of sales", False, False),
        (3, 1, "Restructuring", False, False),
        (4, 1, "Other income/(expense), net", False, False),
        (5, 1, "Provision for income taxes", False, True),
        (6, 1, "Net income", False, False),
        (7, 1, "Basic (in dollars per share)", False, False),
    ]


def test_a_repeated_identifier_is_an_error(config: Config, fake_client: MakeClient, tmp_path: Path) -> None:
    for file in SMALL.parent.iterdir():
        (tmp_path / file.name).write_bytes(file.read_bytes().replace(b'id="f-5"', b'id="f-4"'))
    with pytest.raises(ReportError):
        read(config, fake_client({}), tmp_path / SMALL.name)


def test_a_report_cannot_read_other_files(config: Config, fake_client: MakeClient, tmp_path: Path) -> None:
    for file in SMALL.parent.iterdir():
        changed = file.read_bytes().replace(b'schemaLocation="us-gaap', b'schemaLocation="/etc/us-gaap')
        (tmp_path / file.name).write_bytes(changed)
    with pytest.raises(ReportError, match="outside the report"):
        read(config, fake_client({}), tmp_path / SMALL.name)


@pytest.mark.parametrize(
    ("text", "number"),
    [
        ("no", "0"),
        ("Twenty-one", "21"),
        ("one hundred and five", "105"),
        ("two million three thousand", "2003000"),
    ],
)
def test_numbers_in_words(text: str, number: str) -> None:
    assert number_from_words(text) == number


@pytest.mark.parametrize("text", ["", "several", "5 or six"])
def test_unknown_words_are_an_error(text: str) -> None:
    with pytest.raises(ValueError, match="not a number"):
        number_from_words(text)


def test_a_number_is_never_rounded() -> None:
    assert exact_decimal("-1234.12345678") == Decimal("-1234.12345678")
    for text in ("0.123456789", "1e31", "NaN", "INF"):
        with pytest.raises(ValueError, match="does not fit exactly"):
            exact_decimal(text)


def test_only_main_statements_are_classified() -> None:
    assert classify("1003000 - Statement - BALANCE SHEETS", ["Assets"]) is Statement.BALANCE
    assert classify("1003501 - Statement - BALANCE SHEETS (Parenthetical)", ["Assets"]) is None
    assert classify("2100000 - Disclosure - Segments", ["Assets"]) is None
    assert classify("1002000 - Statement - COMPREHENSIVE INCOME", ["NetIncomeLoss"]) is None


def test_a_statement_can_continue_in_the_next_table() -> None:
    tags = ["Cash", "Inventory", "Assets", "Debt", "Equity", "LiabilitiesAndStockholdersEquity"]
    lines = [
        Line("r", "t", Statement.BALANCE, position, 0, "n", tag, tag, False, False, False)
        for position, tag in enumerate(tags)
    ]
    shown = {1: ["Cash", "Other"], 2: tags[:4], 3: tags[4:], 5: ["Debt", "A", "B"]}
    cells = [(table, tag) for table, found in shown.items() for tag in found]
    assert statement_tables(cells, lines) == {2: Statement.BALANCE, 3: Statement.BALANCE}


@pytest.mark.real
def test_the_real_report_is_complete() -> None:
    config = load_config()
    client = Client(config)
    archive = Archive(config, client)
    path = archive.folder(APPLE_2026) / APPLE_2026.primary
    archive.fetch(APPLE_2026)
    facts, _ = read(config, client, path)
    names = re.findall(r"<ix:non(?:Fraction|Numeric)\b[^>]* id=\"([^\"]+)", path.read_text())
    assert len(facts) == len(names) == len(set(names)) == 1242
    shown = [fact.place.anchor for fact in facts if fact.place.kind is PlaceKind.INLINE]
    assert set(shown) < set(names)
    assert Counter(fact.statement for fact in facts)[Statement.INCOME] == 57


def test_an_amendment_with_only_its_cover_has_no_standard() -> None:
    def report(*namespaces: str) -> SimpleNamespace:
        return SimpleNamespace(
            facts=[SimpleNamespace(qname=SimpleNamespace(namespaceURI=uri)) for uri in namespaces]
        )

    cover = "http://xbrl.sec.gov/dei/2024"
    assert standard_of(report(cover)) == "none"
    assert standard_of(report(cover, "http://xbrl.sec.gov/ecd/2024")) == "none"
    assert standard_of(report(cover, "http://fasb.org/us-gaap/2024")) == "us-gaap"
    with pytest.raises(ReportError, match="unknown accounting standard"):
        standard_of(report(cover, "http://company.com/2024"))


def test_a_report_can_have_its_statements_in_an_exhibit(
    config: Config, fake_client: MakeClient, tmp_path: Path
) -> None:
    folder = tmp_path / "filing"
    shutil.copytree(SMALL.parent, folder)
    page = SMALL.read_text()
    start, end = page.index("<table"), page.index("</table>") + len("</table>")
    head, tail = page[: page.index("<head>")], "</body></html>"
    (folder / SMALL.name).write_text(page[:start] + page[end:])
    (folder / "exhibit.htm").write_text(f"{head}<head><title/></head><body>{page[start:end]}{tail}")
    filing = Filing(1, "0000000001-26-000001", "10-K", "2026-11-03", "2026-09-26", SMALL.name, True)
    files = {
        name: StoredFile(name, type_, "", "", 0)
        for name, type_ in (
            (SMALL.name, "10-K"),
            ("exhibit.htm", "EX-13.1"),
            ("small-20260926.xsd", "EX-101"),
        )
    }
    paths = report_files(filing, files, folder)
    assert [path.name for path in paths] == [SMALL.name, "exhibit.htm"]
    with open_report(config, fake_client({}), paths) as report:
        facts = read_inline(report, filing.accession, read_lines(report))
    whole, _ = read(config, fake_client({}), SMALL)
    assert Counter((one.tag, one.value, one.statement) for one in facts) == Counter(
        (one.tag, one.value, one.statement) for one in whole
    )
    places = {one.place.anchor: one.place.document for one in facts}
    assert places["f-2"] == SMALL.name
    assert places["f-14"] == "exhibit.htm"


def test_a_mark_without_an_identifier_has_no_exact_place(
    config: Config, fake_client: MakeClient, tmp_path: Path
) -> None:
    folder = tmp_path / "filing"
    shutil.copytree(SMALL.parent, folder)
    (folder / SMALL.name).write_text(SMALL.read_text().replace(' id="f-14"', "").replace(' id="f-2"', ""))
    facts, _ = read(config, fake_client({}), folder / SMALL.name)
    unknown = [one for one in facts if one.place.anchor is None and one.place.kind is PlaceKind.STATEMENT]
    whole, _ = read(config, fake_client({}), SMALL)
    assert len(facts) == len(whole)
    assert len(unknown) >= 2
