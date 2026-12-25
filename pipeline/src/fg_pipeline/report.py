"""Loads one report with Arelle. Every file that Arelle needs comes through our own client."""

import logging
import re
import sys
import urllib.parse
from collections.abc import Iterator, Sequence
from contextlib import contextmanager
from pathlib import Path
from typing import Any

import arelle
from arelle import Cntlr, PluginManager
from arelle.ModelValue import qname
from arelle.UrlUtil import IXDS_DOC_SEPARATOR, IXDS_SURROGATE

from fg_pipeline.config import Config
from fg_pipeline.web import Client

SEC_TRANSFORMS = "http://www.sec.gov/inlineXBRL/transformation/2015-08-31"
_UNITS = (
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen "
    "seventeen eighteen nineteen"
).split()
_TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
_WORDS = {
    "no": 0,
    "none": 0,
    "nil": 0,
    **{word: number for number, word in enumerate(_UNITS)},
    **{word: 10 * number for number, word in enumerate(_TENS, start=2)},
}
_GROUPS = {"thousand": 10**3, "million": 10**6, "billion": 10**9, "trillion": 10**12}
# The SEC has more transformations than the standard ones. These change only texts, such as "5 years" or
# "Delaware", so the text stays as the document shows it.
_TEXT_TRANSFORMS = (
    "boolballotbox countrynameen datequarterend durday durhour durmonth durweek durwordsen duryear "
    "edgarprovcountryen entityfilercategoryen exchnameen stateprovnameen"
).split()


# These texts are then not valid values of their type. `facts` checks every number by itself.
_TEXT_VALUE_ERROR = "xmlSchema:valueError"


class ReportError(Exception):
    """A report could not be read completely."""


def number_from_words(text: str) -> str:
    """Read a whole number that is written in English words.

    Parameters
    ----------
    text : str
        For example `one hundred and twenty-three`.

    Returns
    -------
    str
        The number in digits, as Arelle expects it.

    Raises
    ------
    ValueError
        If a word is not known.
    """
    total = group = 0
    words = re.findall(r"[a-z]+", text.lower())
    if not words or re.search(r"\d", text):
        raise ValueError(f"not a number in words: {text}")
    for word in words:
        if word in _WORDS:
            group += _WORDS[word]
        elif word == "hundred":
            group = max(group, 1) * 100
        elif word in _GROUPS:
            total += max(group, 1) * _GROUPS[word]
            group = 0
        elif word not in {"and", "a", "an"}:
            raise ValueError(f"not a number in words: {text}")
    return str(total + group)


def _transforms() -> dict[Any, Any]:
    texts = {qname(SEC_TRANSFORMS, name): str for name in _TEXT_TRANSFORMS}
    return {qname(SEC_TRANSFORMS, "numwordsen"): number_from_words, **texts}


class _Files:
    """Answers where each file is, in place of the network code of Arelle."""

    def __init__(self, config: Config, client: Client, cache: Any, folder: Path) -> None:
        self._client = client
        self._cache = cache
        self._web = (config.data_dir / "web").resolve()
        self._own = (folder.resolve(), self._web, Path(arelle.__file__).resolve().parent)

    def find(
        self,
        url: str | None,
        base: str | None = None,
        reload: bool = False,
        checkModifiedTime: bool = False,
        normalize: bool = False,
        filenameOnly: bool = False,
        allowTransformation: bool = True,
    ) -> str | None:
        """Return the local path of a file, after a download if it is needed."""
        if not url:
            return url
        if base is not None or normalize:
            url = str(self._cache.normalizeUrl(url, base))
        if not url.startswith(("http://", "https://")):
            path = Path(url).resolve()
            if not any(path.is_relative_to(folder) for folder in self._own):
                raise ReportError(f"file outside the report: {url}")
            return str(path)
        built_in = Path(self._cache.urlToCacheFilepath(url, cacheDir=self._cache.builtInCacheDir))
        if built_in.exists():
            return str(built_in)
        parts = urllib.parse.urlsplit(self._client.checked_url(url))
        path = (self._web / parts.netloc / parts.path.lstrip("/")).resolve()
        if not path.is_relative_to(self._web):
            raise ReportError(f"unusual address: {url}")
        if not path.exists() and not filenameOnly:
            self._client.save(url, path)
        return str(path)


@contextmanager
def open_report(config: Config, client: Client, paths: Sequence[Path]) -> Iterator[Any]:
    """Load inline documents or an instance with its taxonomy.

    Arelle keeps global state, so a process can have only one report open.

    Parameters
    ----------
    config : Config
        Settings of the pipeline.
    client : Client
        Client for taxonomy files that are not on disk yet.
    paths : sequence of Path
        The instance, or every inline document of the report with the main one first. They
        must be in one folder.

    Yields
    ------
    arelle.ModelXbrl.ModelXbrl
        The loaded report.

    Raises
    ------
    ReportError
        If Arelle finds any error. The SEC accepted the report, so an error here is ours.
    """
    first, folder = paths[0], paths[0].parent
    controller = Cntlr.Cntlr(logFileName="logToBuffer", disable_persistent_config=True)
    # Arelle never uses the network itself. `_Files` is its only way to get a file.
    controller.webCache.workOffline = True
    controller.webCache.getfilename = _Files(config, client, controller.webCache, folder).find
    controller.modelManager.customTransforms = _transforms()
    # The errors are read from the report. The log of Arelle would only repeat them.
    logging.getLogger("arelle").propagate = False
    try:
        # Some taxonomies nest deeper than the default limit of Python.
        sys.setrecursionlimit(max(sys.getrecursionlimit(), 10_000))
        entry = str(first)
        if len(paths) > 1:
            # The documents share their periods and units, so they are one report. Arelle has a
            # plugin for that.
            PluginManager.addPluginModule("inlineXbrlDocumentSet")
            PluginManager.reset()
            entry = str(folder / IXDS_SURROGATE) + IXDS_DOC_SEPARATOR.join(map(str, paths))
        report = controller.modelManager.load(entry)
        if report is None or report.modelDocument is None:
            raise ReportError(f"{first.name} could not be loaded")
        errors = {str(error) for error in report.errors} - {_TEXT_VALUE_ERROR}
        if errors:
            raise ReportError(f"{first.name} has errors: {sorted(errors)}")
        yield report
    finally:
        controller.modelManager.close()
        controller.close()
