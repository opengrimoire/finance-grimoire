import gzip
import io
import urllib.error
import urllib.request
from collections.abc import Callable, Iterator
from dataclasses import replace
from email.message import Message
from functools import partial
from http.client import BadStatusLine
from pathlib import Path

import pytest

from fg_pipeline import web
from fg_pipeline.config import Config
from fg_pipeline.web import Client, DownloadError, RateLimiter

URL = "https://www.sec.gov/Archives/a.htm"


class Answer(io.BytesIO):
    def __init__(self, body: bytes, **headers: str) -> None:
        super().__init__(body)
        self.headers = Message()
        for name, value in headers.items():
            self.headers[name.replace("_", "-")] = value


type Reply = bytes | Answer | Exception


def failure(status: int, retry_after: str = "") -> urllib.error.HTTPError:
    headers = Message()
    if retry_after:
        headers["Retry-After"] = retry_after
    return urllib.error.HTTPError(URL, status, "", headers, None)


@pytest.fixture
def pauses(monkeypatch: pytest.MonkeyPatch) -> list[float]:
    taken: list[float] = []
    monkeypatch.setattr("time.sleep", taken.append)
    return taken


def client_with(config: Config, answers: list[Reply], requests: list[urllib.request.Request]) -> Client:
    client = Client(config)
    queue: Iterator[Reply] = iter(answers)

    def answer(request: urllib.request.Request, timeout: float) -> Answer:
        requests.append(request)
        item = next(queue)
        if isinstance(item, Exception):
            raise item
        return item if isinstance(item, Answer) else Answer(item)

    client._opener.open = answer  # type: ignore[method-assign, assignment]
    return client


def test_a_request_names_the_project_and_nobody_else(config: Config, pauses: list[float]) -> None:
    requests: list[urllib.request.Request] = []
    assert client_with(config, [b"ok"], requests).get(URL) == b"ok"
    assert requests[0].get_header("User-agent") == "Finance Grimoire contact@opengrimoire.org"


def test_a_busy_server_gets_growing_pauses(config: Config, pauses: list[float]) -> None:
    answers: list[Reply] = [failure(503), OSError("reset"), failure(429, "30"), b"ok"]
    assert client_with(config, answers, []).get(URL) == b"ok"
    assert [pause for pause in pauses if pause >= web.FIRST_PAUSE_SECONDS] == [2.0, 4.0, 30.0]


def test_a_damaged_answer_is_asked_again(config: Config, pauses: list[float]) -> None:
    packed = gzip.compress(b"a report " * 100)
    damaged = packed[:20] + b"\xff" * 10 + packed[30:]
    answers: list[Reply] = [
        BadStatusLine(""),
        Answer(b"half", Content_Length="8"),
        Answer(damaged, Content_Encoding="gzip"),
        Answer(packed[:-12], Content_Encoding="gzip"),
        Answer(packed, Content_Encoding="gzip", Content_Length=str(len(packed))),
    ]
    assert client_with(config, answers, []).get(URL) == b"a report " * 100


@pytest.mark.parametrize("encoding", ["identity", "gzip"])
def test_a_file_has_a_largest_size(config: Config, pauses: list[float], encoding: str) -> None:
    config = replace(config, network=replace(config.network, max_file_bytes=1000))
    body = b"0" * 1001
    answer = Answer(gzip.compress(body) if encoding == "gzip" else body, Content_Encoding=encoding)
    with pytest.raises(DownloadError, match="larger than 1000"):
        client_with(config, [answer], []).get(URL)


def test_a_redirect_is_checked_and_takes_a_slot(config: Config, pauses: list[float]) -> None:
    client = Client(config)
    handler = web._AllowedRedirects(client.checked_url, client._limiter)
    request = urllib.request.Request(URL)
    follow = partial(handler.redirect_request, request, io.BytesIO(), 302, "Found", Message())
    with pytest.raises(DownloadError, match="outside the allowed hosts"):
        follow("https://example.com/a")
    assert pauses == []
    assert follow("https://www.sec.gov/b") is not None
    assert len(pauses) == 1


def test_a_refusal_is_not_repeated(config: Config, pauses: list[float]) -> None:
    requests: list[urllib.request.Request] = []
    with pytest.raises(DownloadError, match="answered 403"):
        client_with(config, [failure(403)], requests).get(URL)
    assert len(requests) == 1


def test_a_request_gives_up(config: Config, pauses: list[float]) -> None:
    with pytest.raises(DownloadError, match="failed 6 times: status 500"):
        client_with(config, [failure(500)] * 6, []).get(URL)


@pytest.mark.parametrize(
    "url",
    [
        "https://example.com/a",
        "file:///etc/passwd",
        "https://www.sec.gov.example.com/a",
        "https://x@www.sec.gov/a",
    ],
)
def test_other_hosts_are_refused(config: Config, url: str) -> None:
    with pytest.raises(DownloadError, match="outside the allowed hosts"):
        Client(config).checked_url(url)


def test_old_taxonomy_addresses_become_https(config: Config) -> None:
    assert Client(config).checked_url("http://xbrl.fasb.org/a.xsd#b") == "https://xbrl.fasb.org/a.xsd"


def test_two_limiters_share_the_slots(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    pauses: list[float] = []
    monkeypatch.setattr("time.time", lambda: 1000.0)
    monkeypatch.setattr("time.sleep", pauses.append)
    limiters = [RateLimiter(tmp_path / "slot", 8), RateLimiter(tmp_path / "slot", 8)]
    for turn in range(4):
        limiters[turn % 2].wait()
    assert pauses == [0.0, 0.125, 0.25, 0.375]


def test_a_damaged_slot_file_starts_again(tmp_path: Path, pauses: list[float]) -> None:
    (tmp_path / "slot").write_bytes(b"\0\0\0")
    RateLimiter(tmp_path / "slot", 8).wait()
    assert pauses == [0.0]


def test_a_download_stops_before_the_disk_is_full(
    config: Config, fake_client: Callable[[dict[str, bytes]], Client], tmp_path: Path
) -> None:
    client = fake_client({"a.htm": b"ok"})
    client._config = replace(config, min_free_bytes=10**18)
    with pytest.raises(DownloadError, match="disk space"):
        client.save(URL, tmp_path / "a.htm")
    assert not (tmp_path / "a.htm").exists()
