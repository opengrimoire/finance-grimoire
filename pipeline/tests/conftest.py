"""Shared parts of the tests. No test uses the network."""

from collections.abc import Callable
from dataclasses import replace
from pathlib import Path

import pytest

from fg_pipeline.config import Config, load_config
from fg_pipeline.web import Client, DownloadError

FIXTURES = Path(__file__).parent / "fixtures"


class FakeClient(Client):
    """Answers from memory and remembers what was asked."""

    def __init__(self, config: Config, answers: dict[str, bytes]) -> None:
        super().__init__(config)
        self.answers = answers
        self.asked: list[str] = []

    def get(self, url: str) -> bytes:
        name = self.checked_url(url).rsplit("/", 1)[-1]
        self.asked.append(name)
        if name not in self.answers:
            raise DownloadError(f"{url} answered 404")
        return self.answers[name]


@pytest.fixture
def config(tmp_path: Path) -> Config:
    """Return the real settings with a temporary data folder."""
    return replace(load_config(), data_dir=tmp_path, min_free_bytes=0)


@pytest.fixture
def fake_client(config: Config) -> Callable[[dict[str, bytes]], FakeClient]:
    """Return a maker of clients that answer from memory."""
    return lambda answers: FakeClient(config, answers)
