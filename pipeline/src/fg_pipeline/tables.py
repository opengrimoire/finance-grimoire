"""Finds the tables of an older document, with the place of every cell."""

import html
import re
from dataclasses import dataclass, field
from decimal import Decimal
from html.parser import HTMLParser

_NUMBER = re.compile(
    r"(?P<open>\()?\s*(?P<minus>[-\u2212\u2013])?\s*[$\u20ac\u00a3]?\s*(?P<open2>\()?\s*"
    r"(?P<digits>\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:\.\d+)?|\.\d+)\s*%?\s*\)?\s*%?"
)
_DASHES = frozenset({"-", "\u2013", "\u2014", "\u2212", "$-", "$\u2013", "$\u2014"})


@dataclass(frozen=True)
class Cell:
    """One cell of a table.

    Attributes
    ----------
    offset : int
        Position of its start tag in the file, in bytes.
    first, last : int
        Columns that it covers.
    text : str
        Its text with single spaces.
    """

    offset: int
    first: int
    last: int
    text: str

    @property
    def number(self) -> Decimal | None:
        """The number that the cell shows, with its sign. A dash is zero."""
        text = self.text.strip()
        if text.replace(" ", "") in _DASHES:
            return Decimal(0)
        match = _NUMBER.fullmatch(text)
        if match is None:
            return None
        value = Decimal(match["digits"].replace(",", ""))
        return -value if match["open"] or match["open2"] or match["minus"] else value


@dataclass
class Table:
    """The rows of one table.

    Attributes
    ----------
    document : str
        Name of the file.
    offset : int
        Position of its start tag in the file, in bytes.
    rows : list of list of Cell
        The cells that have text, by row.
    """

    document: str
    offset: int
    rows: list[list[Cell]] = field(default_factory=list)


@dataclass
class _OpenTable:
    table: Table
    column: int = 0
    spans: dict[int, int] = field(default_factory=dict)
    offset: int | None = None
    width: int = 1
    text: list[str] = field(default_factory=list)


class _TableParser(HTMLParser):
    """Collects tables. The input has one character for each byte, so offsets are in bytes."""

    def __init__(self, source: str, document: str) -> None:
        super().__init__(convert_charrefs=False)
        self.tables: list[Table] = []
        self._open: list[_OpenTable] = []
        self._document = document
        self._lines = [0, *(match.end() for match in re.finditer("\n", source))]

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag == "table":
            table = Table(self._document, self._offset())
            self.tables.append(table)
            self._open.append(_OpenTable(table))
            return
        if not self._open:
            return
        current = self._open[-1]
        if tag == "tr":
            self._end_cell(current)
            current.table.rows.append([])
            current.column = 0
            current.spans = {column: rows - 1 for column, rows in current.spans.items() if rows > 1}
        elif tag in {"td", "th"}:
            self._end_cell(current)
            if not current.table.rows:
                current.table.rows.append([])
            while current.column in current.spans:
                current.column += 1
            values = dict(attrs)
            current.offset = self._offset()
            current.width = _span(values.get("colspan"))
            rows = _span(values.get("rowspan"))
            if rows > 1:
                current.spans.update(
                    dict.fromkeys(range(current.column, current.column + current.width), rows)
                )
        elif tag in {"br", "div", "p"}:
            current.text.append(" ")

    def handle_endtag(self, tag: str) -> None:
        if not self._open:
            return
        if tag in {"td", "th", "tr"}:
            self._end_cell(self._open[-1])
        elif tag == "table":
            self._end_cell(self._open.pop())

    def handle_data(self, data: str) -> None:
        if self._open and self._open[-1].offset is not None:
            raw = data.encode("latin-1")
            try:
                self._open[-1].text.append(raw.decode("utf-8"))
            except UnicodeDecodeError:
                self._open[-1].text.append(raw.decode("cp1252", "replace"))

    def handle_charref(self, name: str) -> None:
        if self._open:
            self._open[-1].text.append(html.unescape(f"&#{name};"))

    def handle_entityref(self, name: str) -> None:
        if self._open:
            self._open[-1].text.append(html.unescape(f"&{name};"))

    def _offset(self) -> int:
        line, character = self.getpos()
        return self._lines[line - 1] + character

    @staticmethod
    def _end_cell(current: _OpenTable) -> None:
        if current.offset is None:
            current.text.clear()
            return
        text = " ".join("".join(current.text).split())
        if text:
            last = current.column + current.width - 1
            current.table.rows[-1].append(Cell(current.offset, current.column, last, text))
        current.column += current.width
        current.offset = None
        current.text.clear()


def _span(value: str | None) -> int:
    return min(max(int(value), 1), 1000) if value and value.isdigit() else 1


def read_tables(document: bytes, name: str) -> list[Table]:
    """Read the tables of a document.

    Parameters
    ----------
    document : bytes
        The original file.
    name : str
        Name of the file.

    Returns
    -------
    list of Table
        All tables in the order of the document. A table inside another one is separate.
    """
    source = document.decode("latin-1")
    parser = _TableParser(source, name)
    parser.feed(source)
    parser.close()
    return parser.tables
