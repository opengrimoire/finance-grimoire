import hashlib
import io
import json
import zipfile
from collections.abc import Callable

import pytest

from conftest import FIXTURES, FakeClient
from fg_pipeline.config import Config
from fg_pipeline.edgar import FILING_SUMMARY, Archive, ArchiveError, Filing, is_needed, parse_documents
from fg_pipeline.web import DownloadError

SEC = FIXTURES / "sec"
HEADER = "0000320193-17-000070-index-headers.html"
FILING = Filing(
    320193, "0000320193-17-000070", "10-K", "2017-11-03", "2017-09-30", "a10-k20179302017.htm", False
)
type MakeClient = Callable[[dict[str, bytes]], FakeClient]


def filing_answers() -> dict[str, bytes]:
    header = (SEC / HEADER).read_bytes()
    names = [name for name, type_ in parse_documents(header.decode()).items() if is_needed(type_)]
    return {HEADER: header, "FilingSummary.xml": b"<x/>", **{name: name.encode() for name in names}}


def test_reports_are_listed_with_older_pages(config: Config, fake_client: MakeClient) -> None:
    listed = json.loads((SEC / "CIK0000320193.json").read_text())
    page = listed["filings"]["files"][0]["name"]
    older = {key: values[-1:] for key, values in listed["filings"]["recent"].items()}
    older["accessionNumber"] = ["0000320193-15-000001"]
    older["filingDate"] = ["2015-10-28"]
    answers = {"CIK0000320193.json": json.dumps(listed).encode(), page: json.dumps(older).encode()}

    client = fake_client(answers)
    filings = Archive(config, client).list_filings([320193], "2016-01-01")
    assert [(filing.accession, filing.inline) for filing in filings] == [
        ("0000320193-17-000070", False),
        ("0000320193-26-000026", True),
    ]
    assert client.asked == ["CIK0000320193.json"]

    filings = Archive(config, fake_client(answers)).list_filings([320193], "2015-01-01")
    assert filings[0].accession == "0000320193-15-000001"


def test_only_statements_and_their_data_are_needed() -> None:
    documents = parse_documents((SEC / HEADER).read_text())
    assert documents["a10-kexhibit1082017.htm"] == "EX-10.8"
    assert [name for name, type_ in documents.items() if is_needed(type_)] == [
        "a10-k20179302017.htm",
        "aapl-20170930.xml",
        "aapl-20170930.xsd",
        "aapl-20170930_cal.xml",
        "aapl-20170930_def.xml",
        "aapl-20170930_lab.xml",
        "aapl-20170930_pre.xml",
    ]


def test_a_name_that_leaves_the_folder_is_refused() -> None:
    header = "&lt;DOCUMENT&gt;\n&lt;TYPE&gt;{}\n&lt;SEQUENCE&gt;1\n&lt;FILENAME&gt;{}\n"
    with pytest.raises(ArchiveError, match="unusual names"):
        parse_documents(header.format("10-K", "../../a.htm"))
    assert parse_documents(header.format("EX-99.1", "../../a.htm")) == {}
    assert parse_documents(header.format("10-K", "a.htm")) == {"a.htm": "10-K"}


@pytest.mark.parametrize(
    ("accession", "primary"),
    [("../../etc", "a.htm"), ("0000000001-17-000001", "../a.htm"), ("0000000001-17-000001", "a.")],
)
def test_a_listed_filing_cannot_leave_the_folder(accession: str, primary: str) -> None:
    with pytest.raises(ArchiveError, match="unusual filing"):
        Filing(1, accession, "10-K", "2017-01-01", "2016-12-31", primary, False)


def test_a_stopped_download_resumes_and_a_changed_file_returns(
    config: Config, fake_client: MakeClient
) -> None:
    answers = filing_answers()
    partial = dict(answers)
    del partial["aapl-20170930_pre.xml"]
    with pytest.raises(DownloadError):
        Archive(config, fake_client(partial)).fetch(FILING)

    client = fake_client(answers)
    archive = Archive(config, client)
    files = archive.fetch(FILING)
    assert len(files) == 8
    assert client.asked == [HEADER, "aapl-20170930_pre.xml", FILING_SUMMARY]
    assert files["aapl-20170930.xml"].url == (
        "https://www.sec.gov/Archives/edgar/data/320193/000032019317000070/aapl-20170930.xml"
    )

    client.asked.clear()
    assert archive.fetch(FILING) == files
    assert client.asked == []

    (archive.folder(FILING) / "aapl-20170930.xml").write_bytes(b"changed")
    assert archive.fetch(FILING) == files
    assert client.asked == [HEADER, "aapl-20170930.xml"]


def test_the_script_of_the_network_is_not_part_of_the_page(config: Config, fake_client: MakeClient) -> None:
    page = b"<html><body><p>1</p></body></html>"
    served = page.replace(b"</body>", b'<script type="text/javascript"  src="/a/b"></script></body>')
    header = b"<DOCUMENT>\n<TYPE>10-K\n<SEQUENCE>1\n<FILENAME>a.htm\n"
    accession = "0000000001-17-000002"
    answers = {"a.htm": served, FILING_SUMMARY: b"<x/>", f"{accession}-index-headers.html": header}
    client = fake_client(answers)
    archive = Archive(config, client)
    filing = Filing(1, accession, "10-K", "2017-01-01", "2016-12-31", "a.htm", False)
    file = archive.fetch(filing)["a.htm"]
    assert (archive.folder(filing) / "a.htm").read_bytes() == page
    assert file.sha256 == hashlib.sha256(page).hexdigest()


def test_a_data_file_that_the_server_cannot_give_comes_from_the_compressed_one(
    config: Config, fake_client: MakeClient
) -> None:
    answers = filing_answers()
    lost = answers.pop("aapl-20170930_pre.xml")
    packed = io.BytesIO()
    with zipfile.ZipFile(packed, "w") as archive:
        archive.writestr("aapl-20170930_pre.xml", lost)
    answers["0000320193-17-000070-xbrl.zip"] = packed.getvalue()
    files = Archive(config, fake_client(answers)).fetch(FILING)
    assert files["aapl-20170930_pre.xml"].sha256 == hashlib.sha256(lost).hexdigest()
    assert files["aapl-20170930_pre.xml"].url.endswith("/0000320193-17-000070-xbrl.zip")
