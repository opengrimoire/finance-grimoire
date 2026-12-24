from dataclasses import replace
from datetime import date
from decimal import Decimal

from fg_pipeline.accuracy import Accuracy, compare
from fg_pipeline.rows import Fact, Place, PlaceKind, Statement
from fg_pipeline.tables import read_tables

FILING = ("0000000001-20-000001", "new.htm")
DOCUMENT = """
<p><ix:nonFraction id="text">900</ix:nonFraction></p>
<table><tr><td>Sales</td><td><ix:nonFraction id="sales">900</ix:nonFraction></td></tr>
<tr><td>Tax</td><td><ix:nonFraction id="tax">70</ix:nonFraction></td></tr>
<tr><td>Repeated sales</td><td>900</td></tr></table>"""


def marked(tag: str, value: int, mark: str, statement: Statement | None = Statement.INCOME) -> Fact:
    period = (date(2020, 1, 1), date(2020, 12, 31))
    place = Place(PlaceKind.INLINE, *FILING, mark)
    return Fact("namespace", tag, "", "USD", *period, Decimal(value), None, None, 0, statement, place)


SALES = marked("Sales", 900, "sales")
TAX = marked("Tax", 70, "tax")


def placed(fact: Fact, cell: str) -> Fact:
    """Give a fact the place that the matcher would write for the cell with this text."""
    offset = DOCUMENT.encode().index(cell.encode())
    return replace(fact, place=Place(PlaceKind.MATCHED, *FILING, f"o{offset}"))


def result(*matched: Fact) -> Accuracy:
    document = DOCUMENT.encode()
    tables = read_tables(document, "new.htm")
    return compare([SALES, TAX], matched, tables, {"new.htm": document})


def test_a_place_is_right_if_its_cell_marks_the_same_number() -> None:
    cells = ('<td><ix:nonFraction id="sales"', '<td><ix:nonFraction id="tax"')
    found = result(placed(SALES, cells[0]), placed(TAX, cells[1]))
    assert found == Accuracy(right=2, statement=2, found=2)


def test_a_place_with_another_mark_is_wrong_and_one_without_a_mark_is_unknown() -> None:
    found = result(placed(SALES, '<td><ix:nonFraction id="tax"'), placed(TAX, "<td>900</td>"))
    assert (found.right, len(found.wrong), found.unmarked) == (0, 1, 1)
    assert found.wrong[0].startswith("Sales")


def test_a_number_without_a_place_is_not_found() -> None:
    missing = replace(TAX, place=Place(PlaceKind.STATEMENT, *FILING, None))
    found = result(placed(SALES, '<td><ix:nonFraction id="sales"'), missing)
    assert (found.right, found.statement, found.found) == (1, 2, 1)
