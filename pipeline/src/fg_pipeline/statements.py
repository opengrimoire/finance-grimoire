"""Reads the statements of a report: their lines, their order and their labels."""

from collections.abc import Iterable, Iterator
from typing import Any

from arelle import XbrlConst

from fg_pipeline.rows import Line, Statement

# Tags that only one of the main statements has. The first group that fits decides.
_MARKERS: tuple[tuple[Statement, frozenset[str]], ...] = (
    (Statement.BALANCE, frozenset({"Assets", "LiabilitiesAndStockholdersEquity"})),
    (
        Statement.CASH_FLOW,
        frozenset(
            {
                "NetCashProvidedByUsedInOperatingActivities",
                "NetCashProvidedByUsedInOperatingActivitiesContinuingOperations",
                "NetCashProvidedByUsedInFinancingActivities",
            }
        ),
    ),
    (
        Statement.INCOME,
        frozenset(
            {
                "IncomeTaxExpenseBenefit",
                "EarningsPerShareBasic",
                "EarningsPerShareDiluted",
                "EarningsPerShareBasicAndDiluted",
            }
        ),
    ),
)


def classify(title: str, tags: Iterable[str]) -> Statement | None:
    """Tell which main statement a group of lines is.

    Parameters
    ----------
    title : str
        Title in the filing, for example `1001000 - Statement - BALANCE SHEETS`.
    tags : iterable of str
        Tags of its lines.

    Returns
    -------
    Statement or None
        The main statement, or None for a note, a detail or another statement.
    """
    parts = title.split(" - ", 2)
    if len(parts) < 3 or parts[1].strip() != "Statement" or "parenthetical" in title.lower():
        return None
    present = set(tags)
    return next((statement for statement, markers in _MARKERS if present & markers), None)


def read_lines(report: Any) -> list[Line]:
    """Read the lines of every statement and note.

    Parameters
    ----------
    report : arelle.ModelXbrl.ModelXbrl
        The loaded report.

    Returns
    -------
    list of Line
        The lines in the order of the filing.
    """
    titles = {
        role: str(report.roleTypes[role][0].definition or role)
        for role in report.relationshipSet(XbrlConst.parentChild).linkRoleUris
        if report.roleTypes.get(role)
    }
    lines: list[Line] = []
    for role, title in sorted(titles.items(), key=lambda item: item[1]):
        tree = report.relationshipSet(XbrlConst.parentChild, role)
        found = [item for root in tree.rootConcepts for item in _walk(tree, root, 0, None)]
        statement = classify(title, (concept.qname.localName for concept, _, _ in found))
        lines.extend(
            Line(
                role=role,
                title=title,
                statement=statement,
                position=position,
                depth=depth,
                namespace=str(concept.qname.namespaceURI),
                tag=str(concept.qname.localName),
                label=str(concept.label(preferred)),
                heading=bool(concept.isAbstract),
                negated=preferred is not None and "negated" in preferred,
            )
            for position, (concept, depth, preferred) in enumerate(found)
        )
    return lines


def _walk(
    tree: Any, concept: Any, depth: int, preferred: str | None
) -> Iterator[tuple[Any, int, str | None]]:
    yield concept, depth, preferred
    for relation in tree.fromModelObject(concept):
        # The rules of XBRL allow no cycles, but the file is not trusted.
        if relation.toModelObject is not None and depth < 50:
            yield from _walk(tree, relation.toModelObject, depth + 1, relation.preferredLabel)
