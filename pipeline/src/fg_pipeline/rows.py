"""The rows that the pipeline writes, and their types in Parquet."""

from dataclasses import dataclass
from datetime import date
from decimal import Context, Decimal, Inexact, InvalidOperation
from enum import StrEnum
from typing import Any

import pyarrow as pa

VALUE_DIGITS = 38
VALUE_DECIMALS = 8
_EXACT = Context(prec=VALUE_DIGITS, traps=[Inexact, InvalidOperation])


class Statement(StrEnum):
    """One of the three main statements."""

    INCOME = "income"
    BALANCE = "balance"
    CASH_FLOW = "cash_flow"


class PlaceKind(StrEnum):
    """How precisely the place of a number is known."""

    INLINE = "inline"
    MATCHED = "matched"
    LATER = "later"
    STATEMENT = "statement"


@dataclass(frozen=True)
class Place:
    """Where a document shows a fact.

    Attributes
    ----------
    kind : PlaceKind
        How precise the place is.
    accession : str
        Filing that has the document. It differs from the filing of the fact only for `later`.
    document : str
        Name of the document.
    anchor : str or None
        Identifier of the element, or None when the exact element is not known.
    """

    kind: PlaceKind
    accession: str
    document: str
    anchor: str | None


@dataclass(frozen=True)
class Fact:
    """One number or text that a company reported.

    Attributes
    ----------
    namespace, tag : str
        What the fact is.
    dimensions : str
        Pairs `axis=member` in alphabetical order, separated by `|`. Empty for the whole company.
    unit : str or None
        For example `USD` or `USD/shares`. None for a text.
    period_start : date or None
        First day. None for a value at one moment.
    period_end : date
        Last day.
    value : Decimal or None
        The exact number. None for a text or for a number that is reported as nil.
    text : str or None
        A short text. A long one stays only in the document.
    decimals : int or None
        Reported precision, as the exponent with the opposite sign. None means exact.
    scale : int
        Power of ten that the document leaves out, for example 6 for millions.
    statement : Statement or None
        Main statement whose table shows the fact.
    place : Place
        Where to find it.
    """

    namespace: str
    tag: str
    dimensions: str
    unit: str | None
    period_start: date | None
    period_end: date
    value: Decimal | None
    text: str | None
    decimals: int | None
    scale: int
    statement: Statement | None
    place: Place


@dataclass(frozen=True)
class Line:
    """One line of a statement, in the order of the company.

    Attributes
    ----------
    role : str
        Identifier of the statement in the filing.
    title : str
        Its title.
    statement : Statement or None
        Which main statement it is, if any.
    position, depth : int
        Order of the line and level of its indentation.
    namespace, tag : str
        What the line shows.
    label : str
        Text of the line.
    heading : bool
        Whether the line has no numbers.
    negated : bool
        Whether the document shows the number with the opposite sign.
    total : bool
        Whether the company shows the line as a total.
    """

    role: str
    title: str
    statement: Statement | None
    position: int
    depth: int
    namespace: str
    tag: str
    label: str
    heading: bool
    negated: bool
    total: bool


def _required(name: str, type_: pa.DataType) -> pa.Field:
    return pa.field(name, type_, nullable=False)


_FILING_FIELDS = [
    _required("cik", pa.int64()),
    _required("accession", pa.string()),
    _required("form", pa.string()),
    _required("filed", pa.date32()),
]

FACT_SCHEMA = pa.schema(
    [
        *_FILING_FIELDS,
        _required("standard", pa.string()),
        _required("namespace", pa.string()),
        _required("tag", pa.string()),
        _required("dimensions", pa.string()),
        pa.field("unit", pa.string()),
        pa.field("period_start", pa.date32()),
        _required("period_end", pa.date32()),
        pa.field("value", pa.decimal128(VALUE_DIGITS, VALUE_DECIMALS)),
        pa.field("text", pa.string()),
        pa.field("decimals", pa.int32()),
        _required("scale", pa.int32()),
        pa.field("statement", pa.string()),
        _required("place_kind", pa.string()),
        _required("place_accession", pa.string()),
        _required("place_document", pa.string()),
        pa.field("place_anchor", pa.string()),
    ]
)

LINE_SCHEMA = pa.schema(
    [
        *_FILING_FIELDS,
        _required("role", pa.string()),
        _required("title", pa.string()),
        pa.field("statement", pa.string()),
        _required("position", pa.int32()),
        _required("depth", pa.int32()),
        _required("namespace", pa.string()),
        _required("tag", pa.string()),
        _required("label", pa.string()),
        _required("heading", pa.bool_()),
        _required("negated", pa.bool_()),
        _required("total", pa.bool_()),
    ]
)


def exact_decimal(text: str) -> Decimal:
    """Read a number without any rounding.

    Parameters
    ----------
    text : str
        The number, for example `-1234.5`.

    Returns
    -------
    Decimal
        The same number with the decimals of the Parquet column.

    Raises
    ------
    ValueError
        If the number does not fit without rounding.
    """
    try:
        value = Decimal(text).quantize(Decimal(1).scaleb(-VALUE_DECIMALS), context=_EXACT)
    except (Inexact, InvalidOperation) as error:
        raise ValueError(f"number does not fit exactly: {text}") from error
    if not value.is_finite():
        raise ValueError(f"number does not fit exactly: {text}")
    return value


def fact_row(fact: Fact) -> dict[str, Any]:
    """Return the columns of a fact, without those of its filing.

    Parameters
    ----------
    fact : Fact
        The fact.

    Returns
    -------
    dict
        Values by column name.
    """
    row = {name: getattr(fact, name) for name in Fact.__dataclass_fields__ if name != "place"}
    return row | {f"place_{name}": getattr(fact.place, name) for name in Place.__dataclass_fields__}
