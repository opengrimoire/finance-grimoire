from dataclasses import replace
from datetime import date

import pytest

from fg_pipeline.companies import CompanyError, check_company, load_companies, select
from fg_pipeline.edgar import Filing
from fg_pipeline.run import missing_quarters

COMPANIES = load_companies()


def report(form: str, filed: str, period: str, cik: int = 320187) -> Filing:
    return Filing(
        cik, f"{cik:010}-{filed[2:4]}-{filed[5:7]}{filed[8:]}00", form, filed, period, "a.htm", True
    )


def test_the_list_has_the_companies_of_the_first_version() -> None:
    assert len(COMPANIES) == 20
    assert [one.id for one in select(COMPANIES, ["nke", "aapl"])] == ["nke", "aapl"]
    with pytest.raises(CompanyError, match="tesla"):
        select(COMPANIES, ["tesla"])


@pytest.mark.parametrize(
    ("name", "period_end", "year"),
    [
        ("nke", date(2025, 5, 31), 2025),
        ("nke", date(2025, 8, 31), 2026),
        ("wmt", date(2026, 1, 31), 2026),
        ("wmt", date(2026, 4, 30), 2027),
        ("jnj", date(2021, 1, 3), 2020),
        ("jnj", date(2021, 4, 4), 2021),
        ("dis", date(2020, 10, 3), 2020),
        ("aapl", date(2016, 12, 31), 2017),
    ],
)
def test_a_fiscal_year_has_the_number_of_the_year_in_which_it_ends(
    name: str, period_end: date, year: int
) -> None:
    assert COMPANIES[name].fiscal_year(period_end) == year


def test_the_annual_report_before_the_first_year_is_needed() -> None:
    nike = COMPANIES["nke"]
    assert nike.needs(report("10-K", "2015-07-23", "2015-05-31"))
    assert not nike.needs(report("10-Q", "2015-04-07", "2015-02-28"))
    assert nike.needs(report("10-Q", "2015-10-07", "2015-08-31"))
    assert not nike.needs(report("10-K", "2014-07-25", "2014-05-31"))


def test_a_report_counts_only_while_its_identifier_belongs_to_the_company() -> None:
    disney = COMPANIES["dis"]
    assert disney.needs(report("10-Q", "2019-02-05", "2018-12-29", 1001039))
    assert not disney.needs(report("10-K", "2019-11-20", "2019-09-28", 1001039))
    assert disney.needs(report("10-K", "2019-11-20", "2019-09-28", 1744489))


def test_differences_with_the_sec_are_found() -> None:
    answer = {"tickers": ["NKE"], "exchanges": ["NYSE"], "sic": "3021", "fiscalYearEnd": "0531"}
    nike = COMPANIES["nke"]
    assert check_company(nike, answer) == []
    assert len(check_company(replace(nike, exchange="Nasdaq", sic=1), answer)) == 2
    assert check_company(nike, answer | {"fiscalYearEnd": "0603"}) == []
    assert len(check_company(nike, answer | {"fiscalYearEnd": "1231"})) == 1


def test_quarters_without_a_report_are_named() -> None:
    nike = replace(COMPANIES["nke"], first_fiscal_year=2025)
    filings = [
        report("10-K", "2024-07-25", "2024-05-31"),
        report("10-Q", "2024-10-03", "2024-08-31"),
        report("10-Q", "2025-01-03", "2024-11-30"),
        report("10-Q", "2025-04-03", "2025-02-28"),
        report("10-K", "2025-07-17", "2025-05-31"),
        report("10-Q", "2025-10-01", "2025-08-31"),
    ]
    assert missing_quarters(nike, filings) == []
    assert missing_quarters(nike, filings[1:]) == ["no annual report of fiscal year 2024"]
    assert missing_quarters(nike, filings[:2] + filings[3:]) == ["2 quarterly reports in fiscal year 2025"]
