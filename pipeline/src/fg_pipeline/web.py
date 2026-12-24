"""A polite HTTP client: one shared speed limit, retries and an allow list of hosts."""

import fcntl
import gzip
import io
import os
import shutil
import time
import urllib.error
import urllib.parse
import urllib.request
import zlib
from collections.abc import Callable
from email.message import Message
from http.client import HTTPException, HTTPResponse, IncompleteRead
from pathlib import Path
from typing import IO

from fg_pipeline.config import Config

FIRST_PAUSE_SECONDS = 2.0
LONGEST_PAUSE_SECONDS = 120.0
RETRIED_STATUS = frozenset({429, 500, 502, 503, 504})


class DownloadError(Exception):
    """A file could not be downloaded."""


class RateLimiter:
    """Gives each request a time slot. A locked file shares the slots between processes.

    Parameters
    ----------
    path : Path
        File that holds the time of the next free slot.
    per_second : float
        Number of slots in one second.
    """

    def __init__(self, path: Path, per_second: float) -> None:
        self._path = path
        self._interval = 1.0 / per_second

    def wait(self) -> None:
        """Take the next free slot and sleep until it starts."""
        self._path.parent.mkdir(parents=True, exist_ok=True)
        with self._path.open("a+", encoding="ascii") as file:
            fcntl.flock(file, fcntl.LOCK_EX)
            file.seek(0)
            now = time.time()
            saved = _number(file.read())
            # A slot far in the future means that the clock of the machine moved back.
            slot = max(now, saved) if saved < now + LONGEST_PAUSE_SECONDS else now
            file.truncate(0)
            file.write(repr(slot + self._interval))
        time.sleep(max(0.0, slot - now))


def _number(text: str) -> float:
    """Read a time. A power cut can damage the file, and then the slots start again from now."""
    try:
        return float(text or 0)
    except ValueError:
        return 0.0


class _AllowedRedirects(urllib.request.HTTPRedirectHandler):
    def __init__(self, check: Callable[[str], str], limiter: RateLimiter) -> None:
        self._check = check
        self._limiter = limiter

    def redirect_request(
        self,
        req: urllib.request.Request,
        fp: IO[bytes],
        code: int,
        msg: str,
        headers: Message,
        newurl: str,
    ) -> urllib.request.Request | None:
        checked = self._check(newurl)
        self._limiter.wait()
        return super().redirect_request(req, fp, code, msg, headers, checked)  # type: ignore[arg-type]


class Client:
    """Downloads public files.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    """

    def __init__(self, config: Config) -> None:
        self._config = config
        self._limiter = RateLimiter(config.data_dir / "next-request", config.network.requests_per_second)
        self._opener = urllib.request.build_opener(_AllowedRedirects(self.checked_url, self._limiter))

    def checked_url(self, url: str) -> str:
        """Return the HTTPS form of an address, or refuse it.

        Parameters
        ----------
        url : str
            Address to check.

        Returns
        -------
        str
            The same address with HTTPS.

        Raises
        ------
        DownloadError
            If the host is not in the configuration.
        """
        parts = urllib.parse.urlsplit(url)
        if parts.scheme not in {"http", "https"} or parts.netloc not in self._config.network.hosts:
            raise DownloadError(f"address outside the allowed hosts: {url}")
        return urllib.parse.urlunsplit(parts._replace(scheme="https", fragment=""))

    def get(self, url: str) -> bytes:
        """Download one file into memory.

        Parameters
        ----------
        url : str
            Address of the file.

        Returns
        -------
        bytes
            The content, without transport compression.

        Raises
        ------
        DownloadError
            If the server refuses the request or every attempt fails.
        """
        request = urllib.request.Request(  # noqa: S310, checked_url allows only HTTPS
            self.checked_url(url),
            headers={"User-Agent": self._config.network.user_agent, "Accept-Encoding": "gzip"},
        )
        pause = FIRST_PAUSE_SECONDS
        failure = ""
        for attempt in range(self._config.network.attempts):
            if attempt > 0:
                time.sleep(pause)
                pause = min(pause * 2, LONGEST_PAUSE_SECONDS)
            self._limiter.wait()
            try:
                with self._opener.open(request, timeout=self._config.network.timeout_seconds) as response:
                    return self._body(url, response)
            except urllib.error.HTTPError as error:
                if error.code not in RETRIED_STATUS:
                    raise DownloadError(f"{url} answered {error.code}") from error
                failure = f"status {error.code}"
                asked = error.headers.get("Retry-After", "")
                if asked.isdigit():
                    pause = min(max(pause, float(asked)), LONGEST_PAUSE_SECONDS)
            except (OSError, HTTPException, EOFError, zlib.error) as error:
                failure = f"{type(error).__name__} {error}"
        raise DownloadError(f"{url} failed {self._config.network.attempts} times: {failure}")

    def _body(self, url: str, response: HTTPResponse) -> bytes:
        """Read an answer of a limited size. Compressed content can claim any size, so both are checked."""
        limit = self._config.network.max_file_bytes
        body = response.read(limit + 1)
        expected = response.headers.get("Content-Length", "")
        if len(body) <= limit and expected.isdigit() and len(body) != int(expected):
            raise IncompleteRead(body, int(expected) - len(body))
        if len(body) <= limit and response.headers.get("Content-Encoding") == "gzip":
            body = gzip.GzipFile(fileobj=io.BytesIO(body)).read(limit + 1)
        if len(body) > limit:
            raise DownloadError(f"{url} is larger than {limit} bytes")
        return body

    def save(self, url: str, path: Path, clean: Callable[[bytes], bytes] | None = None) -> bytes:
        """Download one file to disk. The file appears only when it is complete.

        Parameters
        ----------
        url : str
            Address of the file.
        path : Path
            Place of the new file.
        clean : callable, optional
            Removes what the server adds to the file.

        Returns
        -------
        bytes
            The content of the file.

        Raises
        ------
        DownloadError
            If the download fails or too little disk space would remain.
        """
        body = self.get(url)
        if clean is not None:
            body = clean(body)
        path.parent.mkdir(parents=True, exist_ok=True)
        if shutil.disk_usage(path.parent).free - len(body) < self._config.min_free_bytes:
            raise DownloadError("too little free disk space")
        write_atomically(path, body)
        return body


def write_atomically(path: Path, body: bytes) -> None:
    """Write a file so that a power cut leaves the old content or the new one.

    Parameters
    ----------
    path : Path
        File to write.
    body : bytes
        New content.
    """
    partial = path.with_name(f".{path.name}.{os.getpid()}.part")
    with partial.open("wb") as file:
        file.write(body)
        file.flush()
        os.fsync(file.fileno())
    partial.replace(path)
