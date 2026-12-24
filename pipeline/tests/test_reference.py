import json
from datetime import date
from decimal import Decimal

from fg_pipeline.reference import parse_reference
from fg_pipeline.rows import FACT_SCHEMA

ANSWER = """{"cik": 1, "facts": {"us-gaap": {
    "Revenues": {"label": "Revenues", "units": {"USD": [
        {"start": "2020-01-01", "end": "2020-12-31", "val": 1200000,
         "accn": "a", "form": "10-K", "filed": "2021-02-01"}
    ]}},
    "PriceOfOne": {"label": null, "units": {"USD/shares": [
        {"end": "2020-12-31", "val": 0.1, "accn": "a", "form": "10-K", "filed": "2021-02-01"}
    ]}}
}}}"""


def test_a_number_keeps_its_exact_value_and_its_filing() -> None:
    rows = list(parse_reference(1, json.loads(ANSWER, parse_float=str, parse_int=str)))
    assert [set(row) for row in rows] == [set(FACT_SCHEMA.names)] * 2
    revenue, price = rows
    assert revenue["value"] == Decimal(1200000)
    assert (revenue["period_start"], revenue["period_end"]) == (date(2020, 1, 1), date(2020, 12, 31))
    assert (revenue["accession"], revenue["filed"]) == ("a", date(2021, 2, 1))
    assert price["value"] == Decimal("0.1")
    assert price["period_start"] is None
    assert price["unit"] == "USD/shares"
