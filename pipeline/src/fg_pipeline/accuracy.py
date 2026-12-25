"""Measures how often the matcher of older reports is right.

A newer report marks its numbers. The matcher places the same numbers without seeing the marks, and then the
marks tell which places are right.
"""

import re
from bisect import bisect_right
from collections import defaultdict
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass, replace

from fg_pipeline.companies import Company
from fg_pipeline.config import Config
from fg_pipeline.edgar import Archive, Filing
from fg_pipeline.extract import report_files
from fg_pipeline.facts import read_inline
from fg_pipeline.match import identity, match_facts
from fg_pipeline.report import ReportError, open_report
from fg_pipeline.rows import Fact, PlaceKind
from fg_pipeline.run import read_plan
from fg_pipeline.statements import fact_labels, read_lines
from fg_pipeline.tables import Table, read_tables
from fg_pipeline.web import Client

_MARK = re.compile(rb"<ix:nonfraction\b[^>]*?\sid=[\"']([^\"']+)[\"']", re.IGNORECASE)
# Reports of each company that are measured.
_ANNUAL = 1
_QUARTERLY = 2


@dataclass(frozen=True)
class Accuracy:
    """Result of the matcher in one or more reports.

    Attributes
    ----------
    right : int
        Places whose cell marks the same number.
    wrong : tuple of str
        Places whose cell marks only other numbers, with their tag, period and value.
    unmarked : int
        Places whose cell has no mark, such as a table that repeats numbers for the reader.
    statement : int
        Different numbers of the main statements, without dimensions.
    found : int
        How many of them have a place.
    """

    right: int = 0
    wrong: tuple[str, ...] = ()
    unmarked: int = 0
    statement: int = 0
    found: int = 0

    def __add__(self, other: "Accuracy") -> "Accuracy":
        return Accuracy(
            self.right + other.right,
            self.wrong + other.wrong,
            self.unmarked + other.unmarked,
            self.statement + other.statement,
            self.found + other.found,
        )


def measure_report(config: Config, client: Client, archive: Archive, filing: Filing) -> Accuracy:
    """Run the matcher on a report with marked numbers and check its places.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for files of taxonomies.
    archive : Archive
        The original files.
    filing : Filing
        A report with marked numbers.

    Returns
    -------
    Accuracy
        The result.

    Raises
    ------
    ReportError
        If the report has no marks to compare with.
    """
    if not filing.inline:
        raise ReportError(f"{filing.accession} has no marked numbers")
    files = archive.fetch(filing)
    folder = archive.folder(filing)
    paths = report_files(filing, files, folder)
    with open_report(config, client, paths) as report:
        lines = read_lines(report)
        marked = read_inline(report, filing.accession, lines)
        labels = fact_labels(report)
    documents = {path.name: path.read_bytes() for path in paths}
    tables = [table for name, document in documents.items() for table in read_tables(document, name)]
    hidden: dict[tuple[object, ...], tuple[Fact, frozenset[str]]] = {}
    for fact, names in zip(marked, labels, strict=True):
        place = replace(fact.place, kind=PlaceKind.STATEMENT, anchor=None)
        hidden.setdefault(identity(fact), (replace(fact, place=place, scale=0, statement=None), names))
    facts, names_of = zip(*hidden.values(), strict=True)
    return compare(marked, match_facts(facts, names_of, lines, tables), tables, documents)


def measure_company(config: Config, client: Client, archive: Archive, company: Company) -> Accuracy:
    """Measure the matcher on the oldest marked reports of a company, which look most like its older ones.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for files of taxonomies.
    archive : Archive
        The original files.
    company : Company
        The company.

    Returns
    -------
    Accuracy
        The sum for its first annual report and its first quarterly reports with marks.
    """
    marked = [filing for filing in read_plan(config, company) if filing.inline]
    annual = [filing for filing in marked if filing.form == "10-K"][:_ANNUAL]
    quarterly = [filing for filing in marked if filing.form == "10-Q"][:_QUARTERLY]
    results = (measure_report(config, client, archive, filing) for filing in annual + quarterly)
    return sum(results, Accuracy())


def compare(
    marked: Sequence[Fact], matched: Iterable[Fact], tables: Sequence[Table], documents: Mapping[str, bytes]
) -> Accuracy:
    """Compare the places of the matcher with the marks of the document.

    Parameters
    ----------
    marked : sequence of Fact
        The numbers with the identifiers of their marks.
    matched : iterable of Fact
        The same numbers with the places of the matcher.
    tables : sequence of Table
        Tables of the documents.
    documents : mapping
        The original files by name.

    Returns
    -------
    Accuracy
        The result.
    """
    by_mark = {
        (fact.place.document, fact.place.anchor): fact
        for fact in marked
        if fact.place.kind is PlaceKind.INLINE
    }
    marks: dict[tuple[str, int], set[tuple[object, ...]]] = defaultdict(set)
    for name, document in documents.items():
        cells = sorted(
            cell.offset for table in tables if table.document == name for row in table.rows for cell in row
        )
        for mark in _MARK.finditer(document):
            before = bisect_right(cells, mark.start())
            fact = by_mark.get((name, mark[1].decode("latin-1")))
            if before and fact is not None:
                marks[name, cells[before - 1]].add(identity(fact))
    right = unmarked = 0
    wrong = []
    placed = set()
    for fact in matched:
        if fact.place.kind is not PlaceKind.MATCHED or fact.place.anchor is None:
            continue
        key = identity(fact)
        placed.add(key)
        there = marks.get((fact.place.document, int(fact.place.anchor.removeprefix("o"))))
        if there is None:
            unmarked += 1
        elif key in there:
            right += 1
        else:
            period = f"{fact.period_start or ''}/{fact.period_end}"
            wrong.append(f"{fact.tag} {fact.dimensions} {period} {fact.value} at {fact.place.anchor}")
    statement = {
        identity(fact)
        for fact in marked
        if fact.statement is not None and not fact.dimensions and fact.value is not None
    }
    return Accuracy(right, tuple(wrong), unmarked, len(statement), len(statement & placed))
