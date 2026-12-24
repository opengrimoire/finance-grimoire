"""Finds the numbers of older reports in their documents.

A wrong place is worse than no place. So a number is matched only when its label, its period, its scale, its
sign and its value all fit exactly one cell.
"""

import re
from collections import Counter, defaultdict
from collections.abc import Iterable, Iterator, Sequence
from dataclasses import dataclass, replace
from datetime import date, timedelta
from decimal import Decimal
from difflib import SequenceMatcher

from fg_pipeline.facts import statement_tables
from fg_pipeline.rows import Fact, Line, Place, PlaceKind, Statement
from fg_pipeline.tables import Cell, Table

type Period = tuple[date | None, date]

_TAXONOMY_DATE = re.compile(r"\d{4}(?:-?\d{2}-?\d{2})?")
_ORDER = (Statement.INCOME, Statement.BALANCE, Statement.CASH_FLOW)
_SCALES = (0, 3, 6, 9)
_PERCENT_SCALE = -2
_SAME_LABEL = 0.9
# Rows that must agree on the period of a column.
_VOTES = 3
_YEAR = re.compile(r"\b(?:19|20)\d\d\b")
_OPENING = re.compile(r"\b(?:beginning|opening|start)\b")
_CLOSING = re.compile(r"\b(?:end|ending|closing)\b")
_UNIT_NOTE = re.compile(r"\s*\((?:in|usd|shares)\b[^)]*\)\s*$", re.IGNORECASE)
_LENGTHS = (
    (re.compile(r"\b(?:three|3) months|\bquarter|\b(?:thirteen|13|twelve|12|fourteen|14) weeks"), 80, 100),
    (re.compile(r"\b(?:six|6) months|\b(?:twenty-?six|26|twenty-?four|24) weeks"), 160, 200),
    (re.compile(r"\b(?:nine|9) months|\b(?:thirty-?nine|39|thirty-?six|36|forty|40) weeks"), 245, 290),
    (re.compile(r"\byears?\b|\b(?:twelve|12) months|\b(?:fifty-?t(?:wo|hree)|52|53) weeks"), 350, 380),
)


@dataclass(frozen=True)
class _Hit:
    fact: int
    table: int
    row: int
    cell: Cell
    scale: int
    opens: bool


def match_facts(
    facts: Sequence[Fact], labels: Sequence[frozenset[str]], lines: Sequence[Line], tables: Sequence[Table]
) -> list[Fact]:
    """Give a place to every fact that fits exactly one cell.

    Parameters
    ----------
    facts : sequence of Fact
        Facts of an older report.
    labels : sequence of frozenset of str
        Every label that the company gives to each fact.
    lines : sequence of Line
        Lines of its statements.
    tables : sequence of Table
        Tables of its documents.

    Returns
    -------
    list of Fact
        The same facts in the same order. A matched one has the place, the scale and the statement of its
        cell. A number that several statements show, such as net income, appears once for each of them, as
        in a report with marked numbers.
    """
    signs = _shown_signs(lines)
    names = [frozenset(_normal(label) for label in found) for found in labels]
    hits = list(_hits(facts, names, tables))
    periods = _column_periods(facts, hits, tables)
    fitting = [
        hit
        for hit in hits
        if _in_period(
            facts[hit.fact],
            _row_label(tables[hit.table].rows[hit.row]),
            periods.get((hit.table, hit.cell.last)),
        )
    ]
    fitting = _with_shown_sign(facts, _with_main_scale(facts, fitting), signs)
    fitting.extend(_zeros(facts, names, tables, periods))
    statements = statement_tables(
        [(hit.table, facts[hit.fact].tag) for hit in sorted(fitting, key=lambda hit: hit.table)], lines
    )
    by_fact: dict[int, list[_Hit]] = defaultdict(list)
    for hit in fitting:
        by_fact[hit.fact].append(hit)
    tags: dict[Statement, set[str]] = defaultdict(set)
    for line in lines:
        if line.statement is not None and not line.heading:
            tags[line.statement].add(line.tag)
    sections = {statement: tables[number] for number, statement in statements.items()}
    chosen = [_safe_cells(fact, by_fact[index], statements, tags) for index, fact in enumerate(facts)]
    # A cell with a total of the company does not also show one part of it with the same value.
    totals = {
        (hit.table, hit.cell.offset)
        for fact, found in zip(facts, chosen, strict=True)
        for hit in found
        if not fact.dimensions
    }
    placed: list[Fact] = []
    for fact, found in zip(facts, chosen, strict=True):
        kept = [hit for hit in found if not fact.dimensions or (hit.table, hit.cell.offset) not in totals]
        cells: list[_Hit | None] = [*kept] or [None]
        placed.extend(_with_place(fact, hit, tables, statements, tags, sections) for hit in cells)
    return placed


def _with_place(
    fact: Fact,
    hit: _Hit | None,
    tables: Sequence[Table],
    statements: dict[int, Statement],
    tags: dict[Statement, set[str]],
    sections: dict[Statement, Table],
) -> Fact:
    """Set the cell of a fact, or the table of its statement."""
    if hit is not None:
        document = tables[hit.table].document
        place = replace(fact.place, kind=PlaceKind.MATCHED, document=document, anchor=f"o{hit.cell.offset}")
        return replace(fact, place=place, scale=hit.scale, statement=statements.get(hit.table))
    home = next((name for name in _ORDER if fact.tag in tags[name] and name in sections), None)
    if home is None or fact.dimensions:
        return fact
    table = sections[home]
    return replace(fact, place=replace(fact.place, document=table.document, anchor=f"o{table.offset}"))


def _safe_cells(
    fact: Fact, hits: list[_Hit], statements: dict[int, Statement], tags: dict[Statement, set[str]]
) -> list[_Hit]:
    """Choose one cell in each main statement, or the only cell in the rest of the document."""
    homes = [name for name in _ORDER if fact.tag in tags[name]]
    in_homes = [[hit for hit in hits if statements.get(hit.table) is name] for name in homes]
    if any(in_homes):
        return [hit for found in in_homes if (hit := _only_cell(found)) is not None]
    if fact.dimensions:
        # The label of a row does not say which measure a column of a note shows.
        return []
    # A main statement that shows the same number has another tag for it.
    hit = _only_cell([hit for hit in hits if hit.table not in statements])
    return [] if hit is None else [hit]


def _only_cell(hits: list[_Hit]) -> _Hit | None:
    # A balance closes one period and opens the next one. Both cells are right, and the first is clearer.
    hits = [hit for hit in hits if not hit.opens] or hits
    return hits[0] if len({(hit.table, hit.cell.offset) for hit in hits}) == 1 else None


def _hits(facts: Sequence[Fact], names: Sequence[frozenset[str]], tables: Sequence[Table]) -> Iterator[_Hit]:
    """Yield every cell whose value and label fit a fact."""
    by_digits: dict[tuple[int, ...], list[int]] = defaultdict(list)
    for index, fact in enumerate(facts):
        if fact.value:
            by_digits[_digits(fact.value)].append(index)
    for number, table in enumerate(tables):
        for position, row in enumerate(table.rows):
            label = _row_label(row)
            if not label:
                continue
            for cell in row:
                value = cell.number
                if not value:
                    continue
                for index in by_digits.get(_digits(value), ()):
                    fact = facts[index]
                    scale = _scale(fact, value)
                    if scale is not None and _has_label(names[index], label):
                        yield _Hit(index, number, position, cell, scale, bool(_OPENING.search(label)))


def _zeros(
    facts: Sequence[Fact],
    names: Sequence[frozenset[str]],
    tables: Sequence[Table],
    periods: dict[tuple[int, int], Period],
) -> Iterator[_Hit]:
    """Yield the dashes that fit a zero. Their column already has a period from other rows."""
    by_period: dict[Period, list[int]] = defaultdict(list)
    for index, fact in enumerate(facts):
        if fact.unit is not None and not fact.value:
            by_period[_period(fact)].append(index)
    for number, table in enumerate(tables):
        for position, row in enumerate(table.rows):
            label = _row_label(row)
            for cell in row:
                period = periods.get((number, cell.last))
                if not label or period is None or cell.number != 0:
                    continue
                for index in by_period.get(period, ()):
                    if _has_label(names[index], label):
                        yield _Hit(index, number, position, cell, 0, False)


def _column_periods(
    facts: Sequence[Fact], hits: Iterable[_Hit], tables: Sequence[Table]
) -> dict[tuple[int, int], Period]:
    """Let the rows of each table vote for the period of each column, and check it with the header."""
    votes: dict[tuple[int, int], dict[Period, set[int]]] = defaultdict(lambda: defaultdict(set))
    first_row: dict[int, int] = {}
    widths: dict[tuple[int, int], int] = {}
    for hit in hits:
        column = (hit.table, hit.cell.last)
        votes[column][_period(facts[hit.fact])].add(hit.row)
        first_row[hit.table] = min(first_row.get(hit.table, hit.row), hit.row)
        widths[column] = min(widths.get(column, hit.cell.first), hit.cell.first)
    periods: dict[tuple[int, int], Period] = {}
    for column, found in votes.items():
        ranked = sorted(found.items(), key=lambda item: -len(item[1]))
        period, rows = ranked[0]
        second = len(ranked[1][1]) if len(ranked) > 1 else 0
        table, last = column
        header = " ".join(
            cell.text
            for row in tables[table].rows[: first_row[table]]
            for cell in row
            if cell.first <= last and cell.last >= widths[column]
        )
        checked = _header_fits(header, period)
        if checked is False or len(rows) <= second:
            continue
        if len(rows) >= _VOTES or checked:
            periods[column] = period
    return periods


def _header_fits(header: str, period: Period) -> bool | None:
    """Tell whether a header names the period. None means that it has no date."""
    start, end = period
    text = header.lower()
    if start is not None:
        days = (end - start).days + 1
        named = [low <= days <= high for pattern, low, high in _LENGTHS if pattern.search(text)]
        if named and not any(named):
            return False
    years = {int(year) for year in _YEAR.findall(text)}
    if not years:
        return None
    # A year that ends in the first days of January has the number of the year before.
    fitting = {end.year, end.year - 1} if end.month == 1 and end.day <= 10 else {end.year}
    return bool(years & fitting)


def _with_main_scale(facts: Sequence[Fact], hits: list[_Hit]) -> list[_Hit]:
    """Drop amounts of money that do not have the scale of their table."""
    scales: dict[int, Counter[int]] = defaultdict(Counter)
    for hit in hits:
        if _is_money(facts[hit.fact]):
            scales[hit.table][hit.scale] += 1
    main = {table: found.most_common(1)[0][0] for table, found in scales.items()}
    return [hit for hit in hits if not _is_money(facts[hit.fact]) or hit.scale == main[hit.table]]


def _scale(fact: Fact, shown: Decimal) -> int | None:
    if fact.value is None:
        return None
    if fact.unit is not None and "/" in fact.unit:
        scales: tuple[int, ...] = (0,)
    elif fact.unit == "pure":
        scales = (0, _PERCENT_SCALE)
    else:
        scales = _SCALES
    return next((scale for scale in scales if abs(shown).scaleb(scale) == abs(fact.value)), None)


def _shown_signs(lines: Iterable[Line]) -> dict[str, set[bool]]:
    signs: dict[str, set[bool]] = defaultdict(set)
    for line in lines:
        signs[line.tag].add(line.negated)
    return signs


def _with_shown_sign(facts: Sequence[Fact], hits: list[_Hit], signs: dict[str, set[bool]]) -> list[_Hit]:
    """Drop cells with an unexpected sign.

    A company can show a whole row with the opposite sign and not declare it, such as payments in parentheses.
    That is accepted when at least two cells of the row agree. One cell alone is not enough.
    """
    rows: dict[tuple[int, int, str], dict[int, bool]] = defaultdict(dict)
    for hit in hits:
        fact = facts[hit.fact]
        rows[(hit.table, hit.row, fact.tag)][hit.cell.offset] = _is_flipped(fact, hit.cell)

    def fits(hit: _Hit) -> bool:
        fact = facts[hit.fact]
        if _is_flipped(fact, hit.cell) in signs.get(fact.tag, {False}):
            return True
        cells = rows[(hit.table, hit.row, fact.tag)]
        return len(cells) > 1 and len(set(cells.values())) == 1

    return [hit for hit in hits if fits(hit)]


def _is_flipped(fact: Fact, cell: Cell) -> bool:
    shown = cell.number
    if not fact.value or not shown:
        return False
    return (fact.value > 0) != (shown > 0)


def _in_period(fact: Fact, label: str, column: Period | None) -> bool:
    """Tell whether a fact belongs to a column. A balance can open or close the period of its column."""
    if column is None:
        return False
    if _period(fact) == column:
        return True
    start, end = column
    if fact.period_start is not None or start is None:
        return False
    if _OPENING.search(label):
        return fact.period_end == start - timedelta(days=1)
    return bool(_CLOSING.search(label)) and fact.period_end == end


def _is_money(fact: Fact) -> bool:
    return fact.unit is not None and len(fact.unit) == 3 and fact.unit.isupper()


def _period(fact: Fact) -> Period:
    return fact.period_start, fact.period_end


def _digits(value: Decimal) -> tuple[int, ...]:
    return abs(value).normalize().as_tuple().digits


def _row_label(row: Sequence[Cell]) -> str:
    words = []
    for cell in row:
        if cell.number is not None or cell.text in {"$", "%", "(", ")"}:
            break
        words.append(cell.text)
    return _normal(" ".join(words))


def _normal(label: str) -> str:
    return " ".join(re.findall(r"[a-z0-9]+", _UNIT_NOTE.sub("", label).lower()))


def _has_label(names: frozenset[str], label: str) -> bool:
    if label in names:
        return True
    return any(
        SequenceMatcher(None, name, label, autojunk=False).ratio() >= _SAME_LABEL
        for name in names
        if abs(len(name) - len(label)) <= max(len(name), len(label)) * (1 - _SAME_LABEL) * 2
    )


def add_later_places(facts: Sequence[Fact], later: Iterable[Sequence[Fact]]) -> list[Fact]:
    """Point the numbers without a cell to a later filing that marks the same number.

    Parameters
    ----------
    facts : sequence of Fact
        Facts of an older report.
    later : iterable of sequence of Fact
        Facts of the inline reports after it, the oldest first.

    Returns
    -------
    list of Fact
        The same facts. Some have the place in a later filing, and the scale that this filing uses there.
    """
    missing = {
        identity(fact) for fact in facts if fact.place.kind is PlaceKind.STATEMENT and fact.value is not None
    }
    marks: dict[tuple[object, ...], Fact] = {}
    for report in later:
        found: dict[tuple[object, ...], Fact] = {}
        for fact in report:
            key = identity(fact)
            if fact.place.kind is not PlaceKind.INLINE or key not in missing or key in marks:
                continue
            # The same number can be marked several times. The one in a main statement is the clearest.
            if key not in found or (found[key].statement is None and fact.statement is not None):
                found[key] = fact
        marks.update(found)
    return [
        replace(fact, place=replace(mark.place, kind=PlaceKind.LATER), scale=mark.scale)
        if fact.place.kind is PlaceKind.STATEMENT
        and fact.value is not None
        and (mark := marks.get(identity(fact))) is not None
        else fact
        for fact in facts
    ]


def identity(fact: Fact) -> tuple[object, ...]:
    """Return what a number is about and its value, without its place.

    Parameters
    ----------
    fact : Fact
        The number.

    Returns
    -------
    tuple
        Two reports that give the same number have the same tuple.
    """
    # The namespace of the same taxonomy has a new date each year.
    source = _TAXONOMY_DATE.sub("", fact.namespace)
    return source, fact.tag, fact.dimensions, fact.unit, fact.period_start, fact.period_end, fact.value
