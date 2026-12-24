"""Settings of the pipeline, read from `pipeline.toml`."""

import os
import tomllib
from dataclasses import dataclass
from pathlib import Path

CONFIG_FILE = Path(__file__).resolve().parents[2] / "pipeline.toml"


@dataclass(frozen=True)
class NetworkConfig:
    """Limits and identity of every request.

    Attributes
    ----------
    user_agent : str
        Name and contact address that the SEC asks for.
    requests_per_second : float
        Limit that all processes on the machine share.
    timeout_seconds : float
        Longest wait for one answer.
    attempts : int
        Number of tries before a request fails.
    max_file_bytes : int
        Largest file that the pipeline accepts, before and after decompression.
    hosts : frozenset of str
        The only hosts that the pipeline contacts.
    """

    user_agent: str
    requests_per_second: float
    timeout_seconds: float
    attempts: int
    max_file_bytes: int
    hosts: frozenset[str]


@dataclass(frozen=True)
class Config:
    """All settings of the pipeline.

    Attributes
    ----------
    network : NetworkConfig
        Settings of the requests.
    data_dir : Path
        Folder for original files and results.
    min_free_bytes : int
        A download stops when less space than this would remain.
    archives_url : str
        Address of the folders of filings.
    submissions_url : str
        Address of the lists of filings.
    company_facts_url : str
        Address of the numbers that the SEC read from the filings.
    fails_url : str
        Address of the page with the fails-to-deliver files.
    holdings_url : str
        Address of the page with the data sets of Form 13F.
    workers : int
        Reports that are extracted at the same time.
    """

    network: NetworkConfig
    data_dir: Path
    min_free_bytes: int
    archives_url: str
    submissions_url: str
    company_facts_url: str
    fails_url: str
    holdings_url: str
    workers: int


def load_config(path: Path = CONFIG_FILE) -> Config:
    """Read the settings.

    Parameters
    ----------
    path : Path
        A TOML file with the shape of `pipeline.toml`.

    Returns
    -------
    Config
        The settings, with the data folder of `FG_DATA_DIR` when it is set.
    """
    raw = tomllib.loads(path.read_text(encoding="utf-8"))
    network = raw["network"]
    return Config(
        network=NetworkConfig(
            user_agent=network["user_agent"],
            requests_per_second=float(network["requests_per_second"]),
            timeout_seconds=float(network["timeout_seconds"]),
            attempts=int(network["attempts"]),
            max_file_bytes=int(network["max_file_megabytes"]) * 10**6,
            hosts=frozenset(network["hosts"]),
        ),
        data_dir=Path(os.environ.get("FG_DATA_DIR", raw["storage"]["data_dir"])).expanduser(),
        min_free_bytes=int(raw["storage"]["min_free_gigabytes"]) * 10**9,
        archives_url=raw["sec"]["archives"],
        submissions_url=raw["sec"]["submissions"],
        company_facts_url=raw["sec"]["company_facts"],
        fails_url=raw["sec"]["fails"],
        holdings_url=raw["sec"]["holdings"],
        workers=int(raw["extract"]["workers"]),
    )
