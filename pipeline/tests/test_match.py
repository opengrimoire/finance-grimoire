from collections import Counter
from dataclasses import replace
from datetime import date
from decimal import Decimal

import pytest

from fg_pipeline.config import load_config
from fg_pipeline.edgar import Archive, Filing
from fg_pipeline.facts import read_instance
from fg_pipeline.match import add_later_places, match_facts
from fg_pipeline.report import open_report
from fg_pipeline.rows import Fact, Line, Place, PlaceKind, Statement
from fg_pipeline.statements import fact_labels, read_lines
from fg_pipeline.tables import read_tables
from fg_pipeline.web import Client

APPLE_2017 = Filing(
    320193, "0000320193-17-000070", "10-K", "2017-11-03", "2017-09-30", "a10-k20179302017.htm", False
)
THIS_YEAR = (date(2016, 9, 25), date(2017, 9, 30))
LAST_YEAR = (date(2015, 9, 27), date(2016, 9, 24))
UNKNOWN = Place(PlaceKind.STATEMENT, "0000000001-17-000001", "old.htm", None)

INCOME = """
<p>Net sales grew 6% to $229,234 million.</p>
<table><tr><td></td><td colspan="3">Year ended<br>September&#160;30, 2017</td><td></td>
<td colspan="3">Year ended<br>September&#160;24, 2016</td></tr>
<tr><td>Net sales</td><td>$</td><td>229,234</td><td></td><td></td><td>$</td><td>215,639</td><td></td></tr>
<tr><td>Cost of sales</td><td></td><td>141,048</td><td></td><td></td><td></td><td>131,376</td><td></td></tr>
<tr><td>Other income/(expense), net</td><td></td><td>(2,745</td><td>)</td><td></td><td></td><td>1,348</td>
<td></td></tr>
<tr><td>Provision for income taxes</td><td></td><td>&#8212;</td><td></td><td></td><td></td><td>15,685</td>
<td></td></tr>
<tr><td>Earnings per share</td><td>$</td><td>9.27</td><td></td><td></td><td>$</td><td>8.35</td><td></td></tr>
</table>"""
QUARTERS = """
<table><tr><td></td><td>Fourth quarter 2017</td></tr>
<tr><td>Net sales</td><td>229,234</td></tr><tr><td>Cost of sales</td><td>141,048</td></tr></table>"""


def fact(tag: str, value: str, period: tuple[date | None, date] = THIS_YEAR, unit: str = "USD") -> Fact:
    return Fact(
        "http://fasb.org/us-gaap/2017-01-31",
        tag,
        "",
        unit,
        *period,
        Decimal(value),
        None,
        None,
        0,
        None,
        UNKNOWN,
    )


def line(tag: str, *, negated: bool = False, statement: Statement = Statement.INCOME) -> Line:
    return Line("role", "title", statement, 0, 0, "namespace", tag, tag, False, negated, False)


FACTS = [
    fact("Sales", "229234e6"),
    fact("Sales", "215639e6", LAST_YEAR),
    fact("Cost", "141048e6"),
    fact("Cost", "131376e6", LAST_YEAR),
    fact("Other", "-2745e6"),
    fact("Other", "1348e6", LAST_YEAR),
    fact("Tax", "0"),
    fact("Tax", "15685e6", LAST_YEAR),
    fact("Earnings", "9.27", unit="USD/shares"),
    fact("Earnings", "8.35", LAST_YEAR, "USD/shares"),
]
LABELS = {
    "Sales": "Net sales",
    "Cost": "Cost of sales",
    "Other": "Other income/(expense), net",
    "Tax": "Provision for income taxes",
    "Earnings": "Earnings per share (in dollars per share)",
}
LINES = [line(tag) for tag in LABELS]


def match(document: str, facts: list[Fact], lines: list[Line] = LINES) -> list[Fact]:
    labels = [frozenset({LABELS[found.tag]}) for found in facts]
    return match_facts(facts, labels, lines, read_tables(document.encode(), "old.htm"))


def shown(document: str, found: Fact) -> str | None:
    """Return the text of the cell of a fact, read from the bytes of the document."""
    if found.place.kind is not PlaceKind.MATCHED or found.place.anchor is None:
        return None
    cell = document.encode()[int(found.place.anchor[1:]) :]
    assert cell.startswith(b"<td")
    return cell[cell.index(b">") + 1 : cell.index(b"</td>")].decode()


def test_label_period_scale_and_value_find_the_cell() -> None:
    found = match(INCOME, FACTS)
    cells = [shown(INCOME, one) for one in found]
    assert cells == [
        *("229,234", "215,639", "141,048", "131,376", "(2,745", "1,348", "&#8212;", "15,685", "9.27", "8.35")
    ]
    assert {one.statement for one in found} == {Statement.INCOME}
    assert [one.scale for one in found] == [6, 6, 6, 6, 6, 6, 0, 6, 0, 0]


def test_the_place_is_in_bytes() -> None:
    document = "<p>\u00a1Se\u00f1or \u20ac!</p>\n" + INCOME
    assert shown(document, match(document, FACTS)[0]) == "229,234"


def test_a_column_of_another_length_does_not_match() -> None:
    """A quarter with the same numbers as the year is a different period."""
    assert {one.place.kind for one in match(QUARTERS, FACTS)} == {PlaceKind.STATEMENT}


def test_two_equal_cells_give_no_match() -> None:
    twice = INCOME.replace("</table>", "<tr><td>Net sales</td><td>$</td><td>229,234</td></tr></table>")
    found = match(twice, FACTS)
    assert shown(twice, found[0]) is None
    assert shown(twice, found[1]) == "215,639"


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("<td>Net sales", "<td>Total liabilities"),
        ("229,234</td>", "229,235</td>"),
        ("229,234</td>", "(229,234)</td>"),
    ],
)
def test_another_label_value_or_sign_does_not_match(old: str, new: str) -> None:
    document = INCOME.replace(old, new)
    assert shown(document, match(document, FACTS)[0]) is None


def test_a_whole_row_may_have_the_opposite_sign() -> None:
    document = INCOME.replace("141,048", "(141,048)").replace("131,376", "(131,376)")
    assert [shown(document, one) for one in match(document, FACTS)[2:4]] == ["(141,048)", "(131,376)"]


def test_an_amount_with_another_scale_than_its_table_does_not_match() -> None:
    facts = [replace(FACTS[0], value=Decimal("229234e3")), *FACTS[1:]]
    assert shown(INCOME, match(INCOME, facts)[0]) is None


def test_a_balance_opens_and_closes_a_year() -> None:
    document = INCOME.replace(
        "</table>",
        "<tr><td>Cash, beginning of the year</td>"
        "<td></td><td>20,484</td><td></td><td></td><td></td><td>21,120</td>"
        "</tr><tr><td>Cash, end of the year</td>"
        "<td></td><td>20,289</td><td></td><td></td><td></td><td>20,484</td>"
        "</tr></table>",
    )
    balances = [
        fact("Cash", value, (None, day))
        for value, day in (
            ("20289e6", date(2017, 9, 30)),
            ("20484e6", date(2016, 9, 24)),
            ("21120e6", date(2015, 9, 26)),
        )
    ]
    labels = [frozenset({LABELS[one.tag]}) for one in FACTS]
    cash = frozenset({"Cash, beginning of the year", "Cash, end of the year"})
    found = match_facts(
        [*FACTS, *balances],
        [*labels, cash, cash, cash],
        [*LINES, line("Cash")],
        read_tables(document.encode(), "old.htm"),
    )[-3:]
    assert [shown(document, one) for one in found] == ["20,289", "20,484", "21,120"]
    middle = found[1].place.anchor
    assert middle is not None
    assert int(middle[1:]) > document.encode().index(b"Cash, end"), "the closing balance is preferred"


def test_a_part_does_not_take_the_cell_of_the_total() -> None:
    part = replace(FACTS[0], dimensions="Segment=Europe")
    found = match(INCOME, [*FACTS, part])
    assert shown(INCOME, found[0]) == "229,234"
    assert shown(INCOME, found[-1]) is None


def test_a_number_without_a_cell_opens_its_statement() -> None:
    found = match(INCOME, [*FACTS, fact("Cost", "77e6")])[-1]
    assert found.place.kind is PlaceKind.STATEMENT
    assert found.place.anchor == f"o{INCOME.encode().index(b'<table>')}"


def test_a_number_in_two_statements_has_a_place_in_each() -> None:
    """Net income ends one statement and starts another. Each statement opens its own cell."""
    other = """
<table><tr><td></td><td>Year ended September 30, 2017</td><td>Year ended September 24, 2016</td></tr>
<tr><td>Cost of sales</td><td>141,048</td><td>131,376</td></tr>
<tr><td>Other income/(expense), net</td><td>(2,745)</td><td>1,348</td></tr>
<tr><td>Paid taxes</td><td>12,901</td><td>15,685</td></tr></table>"""
    document = INCOME + other
    paid = [fact("Paid", "12901e6"), fact("Paid", "15685e6", LAST_YEAR)]
    flow = [line(tag, statement=Statement.CASH_FLOW) for tag in ("Cost", "Paid", "Other")]
    labels = [frozenset({LABELS.get(one.tag, "Paid taxes")}) for one in [*FACTS, *paid]]
    lines = [line(tag) for tag in ("Sales", "Cost", "Tax", "Other", "Earnings")]
    found = match_facts([*FACTS, *paid], labels, [*lines, *flow], read_tables(document.encode(), "old.htm"))
    cost = [one for one in found if one.tag == "Cost" and one.period_end == THIS_YEAR[1]]
    assert [(one.statement, shown(document, one)) for one in cost] == [
        (Statement.INCOME, "141,048"),
        (Statement.CASH_FLOW, "141,048"),
    ]


def test_a_later_filing_can_mark_the_same_number() -> None:
    accession = "0000000001-19-000001"
    marked = replace(
        FACTS[0],
        namespace="http://fasb.org/us-gaap/2019-01-31",
        place=Place(PlaceKind.INLINE, accession, "new.htm", "f-7"),
        scale=3,
    )
    main = replace(marked, statement=Statement.INCOME, place=replace(marked.place, anchor="f-9"))
    other = replace(marked, value=Decimal(1), place=replace(marked.place, anchor="f-8"))
    found = add_later_places(FACTS[:2], [[other, marked, main], [replace(main, place=UNKNOWN)]])
    assert found[0].place == Place(PlaceKind.LATER, accession, "new.htm", "f-9")
    assert found[0].scale == 3
    assert found[1] == FACTS[1]


def test_the_statements_can_be_in_an_exhibit() -> None:
    labels = [frozenset({LABELS[one.tag]}) for one in FACTS]
    main = b"<table><tr><td>Item 8</td><td>15</td></tr></table>"
    tables = [*read_tables(main, "old.htm"), *read_tables(INCOME.encode(), "exhibit.htm")]
    found = match_facts(FACTS, labels, LINES, tables)
    alone = match_facts(FACTS, labels, LINES, read_tables(INCOME.encode(), "exhibit.htm"))
    assert {one.place.document for one in found} == {"exhibit.htm"}
    assert found == alone


def test_spans_keep_the_columns_in_line() -> None:
    tables = read_tables(
        b'<table><tr><td rowspan="2">A</td><td colspan="2">B</td></tr><tr><td>C</td><td>D</td></tr></table>',
        "old.htm",
    )
    assert [[(cell.text, cell.first, cell.last) for cell in row] for row in tables[0].rows] == [
        [("A", 0, 0), ("B", 1, 2)],
        [("C", 1, 1), ("D", 2, 2)],
    ]


@pytest.mark.real
def test_the_real_older_report_has_most_places() -> None:
    config = load_config()
    client = Client(config)
    archive = Archive(config, client)
    files = archive.fetch(APPLE_2017)
    folder = archive.folder(APPLE_2017)
    assert "aapl-20170930.xml" in files
    with open_report(config, client, [folder / "aapl-20170930.xml"]) as report:
        lines, labels = read_lines(report), fact_labels(report)
        facts = read_instance(report, APPLE_2017.accession, APPLE_2017.primary)
    document = (folder / APPLE_2017.primary).read_bytes()
    found = match_facts(facts, labels, lines, read_tables(document, APPLE_2017.primary))
    tags = {one.tag for one in lines if one.statement is not None}
    numbers = [one for one in found if one.tag in tags and one.value is not None and not one.dimensions]
    kinds = Counter(one.place.kind for one in numbers)
    assert kinds[PlaceKind.MATCHED] / len(numbers) > 0.95
