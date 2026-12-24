"""Lists the filings of a company and keeps their original files."""

import hashlib
import html
import io
import json
import logging
import re
import zipfile
from collections.abc import Iterable, Iterator
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

from fg_pipeline.config import Config
from fg_pipeline.web import Client, DownloadError, write_atomically

REPORT_FORMS = frozenset({"10-K", "10-Q", "10-K/A", "10-Q/A", "10-KT", "10-QT"})
MANIFEST = "manifest.json"
FILING_SUMMARY = "FilingSummary.xml"
_DOCUMENT = re.compile(
    r"<DOCUMENT>\s*<TYPE>(?P<type>[^\n<]+)\s*<SEQUENCE>[^\n]*\s*<FILENAME>(?P<name>[^\n<]+)"
)
# The network in front of the SEC adds its own script to each page. It is not part of the filing: without it,
# a page is equal to the one in the text file of the whole submission.
_ADDED_SCRIPT = re.compile(
    rb"<script type=\"text/javascript\"\s+src=\"/[^\"<>]*\"></script>(?=</body>)", re.IGNORECASE
)
_SAFE_NAME = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9_-])?")
_ACCESSION = re.compile(r"\d{10}-\d{2}-\d{6}", re.ASCII)
_DATA_TYPE = "EX-101."
_log = logging.getLogger(__name__)


class ArchiveError(Exception):
    """A filing has something that the pipeline does not accept."""


@dataclass(frozen=True)
class Filing:
    """One report that a company sent to the SEC.

    Attributes
    ----------
    cik : int
        Identifier of the company at the SEC.
    accession : str
        Identifier of the filing, with dashes.
    form : str
        Type of report, for example `10-K`.
    filed : str
        Date of the filing.
    period : str
        Last day of the reported period.
    primary : str
        Name of the main document.
    inline : bool
        Whether the numbers are marked in the document.
    xbrl : bool
        Whether the filing has data at all. Some amendments add only a text.

    Raises
    ------
    ArchiveError
        If the identifier or the name of the main document could lead outside its folder.
    """

    cik: int
    accession: str
    form: str
    filed: str
    period: str
    primary: str
    inline: bool
    xbrl: bool = True

    def __post_init__(self) -> None:
        """Refuse a text that is not safe as the name of a folder or a file."""
        safe = _ACCESSION.fullmatch(self.accession) and _SAFE_NAME.fullmatch(self.primary)
        if not safe:
            raise ArchiveError(f"unusual filing: {self.accession!r}, {self.primary!r}")


@dataclass(frozen=True)
class StoredFile:
    """An original file on disk.

    Attributes
    ----------
    name : str
        Name of the file, which is the same at the SEC.
    type : str
        Type of document that the filing gives, for example `EX-101.INS`.
    url : str
        Address at the SEC.
    sha256 : str
        Hash of the content.
    size : int
        Size in bytes.
    """

    name: str
    type: str
    url: str
    sha256: str
    size: int


def parse_submissions(cik: int, recent: dict[str, list[Any]], since: str) -> Iterator[Filing]:
    """Read the reports from a list of filings.

    Parameters
    ----------
    cik : int
        Identifier of the company.
    recent : dict
        Columns of the list, as the SEC publishes them.
    since : str
        First filing date. Very old filings have no main document.

    Yields
    ------
    Filing
        Each quarterly or annual report, in the order of the list.
    """
    columns = (
        "form",
        "accessionNumber",
        "filingDate",
        "reportDate",
        "primaryDocument",
        "isInlineXBRL",
        "isXBRL",
    )
    for form, accession, filed, period, primary, inline, xbrl in zip(
        *(recent[column] for column in columns), strict=True
    ):
        if form in REPORT_FORMS and filed >= since:
            yield Filing(cik, accession, form, filed, period, primary, bool(inline), bool(xbrl))


def parse_documents(header: str) -> dict[str, str]:
    """Read the documents of a filing from its header page.

    Parameters
    ----------
    header : str
        Content of the `-index-headers.html` page.

    Returns
    -------
    dict
        Type of each document by its name.

    Raises
    ------
    ArchiveError
        If a needed document has a name that is not safe as the name of a file.
    """
    text = html.unescape(header)
    documents = {match["name"].strip(): match["type"].strip() for match in _DOCUMENT.finditer(text)}
    # A name becomes a path on disk, so anything unusual is refused.
    unsafe = {name for name in documents if not _SAFE_NAME.fullmatch(name)}
    needed = sorted(name for name in unsafe if is_needed(documents[name]))
    if needed:
        raise ArchiveError(f"unusual names of documents: {needed}")
    return {name: type_ for name, type_ in documents.items() if name not in unsafe}


def is_needed(type_: str) -> bool:
    """Tell whether a document can hold statements or their data.

    Parameters
    ----------
    type_ : str
        Type of the document.

    Returns
    -------
    bool
        True for reports, annual reports to shareholders and XBRL files.
    """
    return type_ in REPORT_FORMS or type_.startswith(("EX-13", _DATA_TYPE))


class Archive:
    """The original files on this machine.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for the downloads.
    """

    def __init__(self, config: Config, client: Client) -> None:
        self._config = config
        self._client = client

    def folder(self, filing: Filing) -> Path:
        """Return the folder of a filing.

        Parameters
        ----------
        filing : Filing
            The filing.

        Returns
        -------
        Path
            Its folder, which may not exist yet.
        """
        return self._config.data_dir / "sec" / str(filing.cik) / filing.accession

    def url(self, filing: Filing, name: str) -> str:
        """Return the address of a file at the SEC.

        Parameters
        ----------
        filing : Filing
            The filing.
        name : str
            Name of the file.

        Returns
        -------
        str
            Its address.
        """
        return f"{self._config.archives_url}/{filing.cik}/{filing.accession.replace('-', '')}/{name}"

    def submissions(self, cik: int) -> dict[str, Any]:
        """Download what the SEC says about an identifier, with its newest filings.

        Parameters
        ----------
        cik : int
            The identifier.

        Returns
        -------
        dict
            The answer.
        """
        name = f"CIK{cik:010d}.json"
        path = self._config.data_dir / "sec" / str(cik) / name
        answer: dict[str, Any] = json.loads(self._client.save(f"{self._config.submissions_url}/{name}", path))
        return answer

    def company_facts(self, cik: int) -> dict[str, Any]:
        """Download the numbers that the SEC read from the filings of an identifier.

        Parameters
        ----------
        cik : int
            The identifier.

        Returns
        -------
        dict
            The answer. Each number is a text, because a binary fraction is not exact.
        """
        name = f"CIK{cik:010d}.json"
        path = self._config.data_dir / "sec" / str(cik) / "companyfacts.json"
        body = self._client.save(f"{self._config.company_facts_url}/{name}", path)
        answer: dict[str, Any] = json.loads(body, parse_float=str, parse_int=str)
        return answer

    def list_filings(self, ciks: Iterable[int], since: str) -> list[Filing]:
        """Download the current lists of filings of a company.

        Parameters
        ----------
        ciks : iterable of int
            Every identifier that the company has had.
        since : str
            First filing date, for example `2016-01-01`.

        Returns
        -------
        list of Filing
            The reports, oldest first. Some have no XBRL data.
        """
        filings: list[Filing] = []
        for cik in ciks:
            folder = self._config.data_dir / "sec" / str(cik)
            answer = self.submissions(cik)
            filings.extend(parse_submissions(cik, answer["filings"]["recent"], since))
            for older in answer["filings"]["files"]:
                if older["filingTo"] >= since:
                    url = f"{self._config.submissions_url}/{older['name']}"
                    page = self._client.save(url, folder / Path(older["name"]).name)
                    filings.extend(parse_submissions(cik, json.loads(page), since))
        return sorted(
            {filing.accession: filing for filing in filings}.values(),
            key=lambda filing: (filing.filed, filing.accession),
        )

    def fetch(self, filing: Filing) -> dict[str, StoredFile]:
        """Make sure that every needed file of a filing is on disk.

        A file with the right hash is not downloaded again.

        Parameters
        ----------
        filing : Filing
            The filing.

        Returns
        -------
        dict
            The files by name.
        """
        folder = self.folder(filing)
        stored = self.stored(filing)
        intact = {name: file for name, file in stored.items() if _is_intact(folder / name, file)}
        if stored and len(intact) == len(stored):
            return stored
        header = self._client.get(self.url(filing, f"{filing.accession}-index-headers.html"))
        needed = {
            name: type_
            for name, type_ in parse_documents(header.decode("utf-8", "replace")).items()
            if is_needed(type_)
        }
        needed[FILING_SUMMARY] = "XML"
        files: dict[str, StoredFile] = {}
        for name, type_ in needed.items():
            if name in intact:
                files[name] = intact[name]
                continue
            url = self.url(filing, name)
            path = folder / name
            # Files appear only when they are complete, so one from an interrupted run is good.
            if name not in stored and path.exists():
                body = path.read_bytes()
            else:
                url, body = self._download(filing, name, type_)
            files[name] = StoredFile(name, type_, url, hashlib.sha256(body).hexdigest(), len(body))
        # The manifest comes last, so it always lists every file of the filing.
        manifest = {"filing": asdict(filing), "files": [asdict(file) for file in files.values()]}
        write_atomically(folder / MANIFEST, json.dumps(manifest, indent=1).encode())
        return files

    def _download(self, filing: Filing, name: str, type_: str) -> tuple[str, bytes]:
        """Save one file and return its address with its content.

        The SEC cannot serve a few old data files, but it also has them in one compressed file per filing.
        """
        url = self.url(filing, name)
        path = self.folder(filing) / name
        try:
            return url, self._client.save(url, path, _without_added_script)
        except DownloadError as error:
            if not type_.startswith(_DATA_TYPE):
                raise
            packed = self.url(filing, f"{filing.accession}-xbrl.zip")
            _log.warning("%s. It comes from %s", error, packed)
            body = _unpack(self._client.get(packed), name, self._config.network.max_file_bytes)
            if body is None:
                raise
            write_atomically(path, body)
            return packed, body

    def stored(self, filing: Filing) -> dict[str, StoredFile]:
        """Read which files of a filing are on disk.

        Parameters
        ----------
        filing : Filing
            The filing.

        Returns
        -------
        dict
            The files by name. It is empty before the first complete download.
        """
        path = self.folder(filing) / MANIFEST
        if not path.exists():
            return {}
        manifest = json.loads(path.read_text(encoding="utf-8"))
        return {file["name"]: StoredFile(**file) for file in manifest["files"]}


def _unpack(packed: bytes, name: str, limit: int) -> bytes | None:
    """Return one file of a compressed file, or None. A file can claim any size, so it has a limit."""
    try:
        with zipfile.ZipFile(io.BytesIO(packed)) as archive, archive.open(name) as file:
            body = file.read(limit + 1)
    except (KeyError, zipfile.BadZipFile):
        return None
    return body if len(body) <= limit else None


def _without_added_script(page: bytes) -> bytes:
    return _ADDED_SCRIPT.sub(b"", page)


def _is_intact(path: Path, file: StoredFile) -> bool:
    return (
        path.exists()
        and path.stat().st_size == file.size
        and hashlib.sha256(path.read_bytes()).hexdigest() == file.sha256
    )
