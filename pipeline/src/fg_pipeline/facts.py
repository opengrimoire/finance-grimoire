"""Turns a loaded report into rows of facts."""

import re
from collections import Counter, defaultdict
from collections.abc import Iterable, Sequence
from dataclasses import replace
from datetime import date, timedelta
from typing import Any

from fg_pipeline.report import ReportError
from fg_pipeline.rows import Fact, Line, Place, PlaceKind, Statement, exact_decimal

_VALID = 4  # Arelle: the value fits its type.
_SEC_TAXONOMIES = "http://xbrl.sec.gov/"
_INLINE = "http://www.xbrl.org/2013/inlineXBRL"
_PLAIN_UNITS = frozenset({"http://www.xbrl.org/2003/iso4217", "http://www.xbrl.org/2003/instance"})
_SAFE_ANCHOR = re.compile(r"[A-Za-z_][A-Za-z0-9_.-]*")
_LONGEST_TEXT = 500
# A table belongs to a statement when it has at least this share of tags from it.
_TABLE_SHARE = 0.6


def standard_of(report: Any) -> str:
    """Return the accounting standard of a report.

    Parameters
    ----------
    report : arelle.ModelXbrl.ModelXbrl
        The loaded report.

    Returns
    -------
    str
        `us-gaap`, `ifrs`, or `none` for an amendment without financial statements.

    Raises
    ------
    ReportError
        If the report uses another standard.
    """
    used = {fact.qname.namespaceURI for fact in report.facts}
    if any("/us-gaap/" in namespace for namespace in used):
        return "us-gaap"
    if any("/ifrs" in namespace for namespace in used):
        return "ifrs"
    if used and all(namespace.startswith(_SEC_TAXONOMIES) for namespace in used):
        return "none"
    raise ReportError("unknown accounting standard")


def read_inline(report: Any, accession: str, lines: Sequence[Line]) -> list[Fact]:
    """Read the facts of an inline document.

    Parameters
    ----------
    report : arelle.ModelXbrl.ModelXbrl
        The loaded report.
    accession : str
        Identifier of the filing.
    lines : sequence of Line
        Lines of its statements.

    Returns
    -------
    list of Fact
        One row for each marked element, in the order of the document.

    Raises
    ------
    ReportError
        If an identifier is repeated or not safe, or if a number is not valid.
    """
    facts = [_read(fact, _inline_place(fact, accession)) for fact in report.facts]
    places = Counter((fact.place.document, fact.place.anchor) for fact in facts)
    repeated = [place for place, count in places.items() if count > 1]
    if any(anchor is not None for _, anchor in repeated):
        raise ReportError(f"identifiers appear more than once: {repeated[:5]}")
    tables = [next(fact.iterancestors("{*}table"), None) for fact in report.facts]
    found = statement_tables(
        [(id(table), fact.tag) for fact, table in zip(facts, tables, strict=True)], lines
    )
    return [
        replace(fact, statement=found.get(id(table)) if table is not None else None)
        for fact, table in zip(facts, tables, strict=True)
    ]


def read_instance(report: Any, accession: str, document: str) -> list[Fact]:
    """Read the facts of an older report, whose document has no marks.

    Parameters
    ----------
    report : arelle.ModelXbrl.ModelXbrl
        The loaded report.
    accession : str
        Identifier of the filing.
    document : str
        Name of the main document.

    Returns
    -------
    list of Fact
        One row for each fact, with only the document as its place.
    """
    place = Place(PlaceKind.STATEMENT, accession, document, None)
    return [_read(fact, place) for fact in report.facts]


def statement_tables(cells: Iterable[tuple[int, str]], lines: Iterable[Line]) -> dict[int, Statement]:
    """Find the tables of the main statements.

    The best table has the most lines of the statement. A statement can continue in the next tables.

    Parameters
    ----------
    cells : iterable of tuple
        Table and tag of each number, in the order of the document.
    lines : iterable of Line
        Lines of the statements.

    Returns
    -------
    dict
        The main statement of each table that shows one.
    """
    wanted: dict[Statement, set[str]] = defaultdict(set)
    for line in lines:
        if line.statement is not None and not line.heading:
            wanted[line.statement].add(line.tag)
    tables: dict[int, set[str]] = {}
    for table, tag in cells:
        tables.setdefault(table, set()).add(tag)
    order = list(tables)
    found: dict[int, Statement] = {}
    for statement, tags in wanted.items():
        shared = [len(tables[table] & tags) for table in order]
        if not any(shared):
            continue
        best = shared.index(max(shared))
        found[order[best]] = statement
        for step in (-1, 1):
            place = best + step
            while (
                0 <= place < len(order)
                and order[place] not in found
                and shared[place] >= _TABLE_SHARE * len(tables[order[place]])
            ):
                found[order[place]] = statement
                place += step
    return found


def _inline_place(fact: Any, accession: str) -> Place:
    document = str(fact.modelDocument.basename)
    anchor = str(fact.id or "")
    if anchor and not _SAFE_ANCHOR.fullmatch(anchor):
        raise ReportError(f"{fact.qname} has an identifier that is not safe in {document}")
    if not anchor or next(fact.iterancestors(f"{{{_INLINE}}}hidden"), None) is not None:
        return Place(PlaceKind.STATEMENT, accession, document, None)
    return Place(PlaceKind.INLINE, accession, document, anchor)


def _read(fact: Any, place: Place) -> Fact:
    context = fact.context
    if context is None or context.isForeverPeriod:
        raise ReportError(f"{fact.qname} has no period")
    value = text = decimals = None
    scale = 0
    if fact.isNumeric:
        if not fact.isNil:
            if fact.xValid < _VALID:
                raise ReportError(f"{fact.qname} has a number that is not valid: {fact.value}")
            value = exact_decimal(fact.value)
            decimals = None if fact.decimals in {None, "INF"} else int(fact.decimals)
        scale = getattr(fact, "scaleInt", None) or 0
    elif not fact.isNil:
        words = " ".join(str(fact.value).split())
        text = words if len(words) <= _LONGEST_TEXT and "<" not in words else None
    return Fact(
        namespace=str(fact.qname.namespaceURI),
        tag=str(fact.qname.localName),
        dimensions=_dimensions(context),
        unit=_unit(fact.unit) if fact.isNumeric else None,
        period_start=None if context.isInstantPeriod else context.startDatetime.date(),
        period_end=_last_day(context),
        value=value,
        text=text,
        decimals=decimals,
        scale=scale,
        statement=None,
        place=place,
    )


def _last_day(context: Any) -> date:
    # Arelle gives the midnight after the last day.
    end: date = (context.instantDatetime if context.isInstantPeriod else context.endDatetime).date()
    return end - timedelta(days=1)


def _dimensions(context: Any) -> str:
    def name(member: Any) -> str:
        if member.isExplicit:
            return str(member.memberQname)
        return " ".join(member.typedMember.stringValue.split())

    return "|".join(sorted(f"{axis}={name(member)}" for axis, member in context.qnameDims.items()))


def _unit(unit: Any) -> str:
    def side(measures: Iterable[Any]) -> str:
        return "*".join(
            measure.localName if measure.namespaceURI in _PLAIN_UNITS else str(measure)
            for measure in measures
        )

    above, below = unit.measures
    return f"{side(above)}/{side(below)}" if below else side(above)
