"""Commands of the pipeline. Run `python -m fg_pipeline --help`."""

import argparse
import logging
import sys

from fg_pipeline.config import load_config
from fg_pipeline.edgar import Archive
from fg_pipeline.extract import extract_company, extract_report
from fg_pipeline.web import Client


def main(arguments: list[str]) -> int:
    """Run one command.

    Parameters
    ----------
    arguments : list of str
        Arguments of the command line, without the name of the program.

    Returns
    -------
    int
        Exit code.
    """
    parser = argparse.ArgumentParser(prog="fg_pipeline", description="Turns SEC filings into Parquet files.")
    commands = parser.add_subparsers(required=True)
    extract = commands.add_parser("extract", help="extract the reports of one company")
    extract.add_argument("name", help="name of the result, for example aapl")
    extract.add_argument("--cik", type=int, action="append", required=True, help="identifier at the SEC")
    extract.add_argument("--since", required=True, help="first filing date, for example 2016-01-01")
    extract.add_argument(
        "--accession",
        action="append",
        default=[],
        help="extract only this filing, and do not change the files of the company",
    )
    options = parser.parse_args(arguments)

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(message)s", stream=sys.stderr)
    config = load_config()
    client = Client(config)
    archive = Archive(config, client)
    filings = archive.list_filings(options.cik, options.since)
    if options.accession:
        unknown = set(options.accession) - {filing.accession for filing in filings}
        if unknown:
            parser.error(f"not in the list of filings: {sorted(unknown)}")
        for filing in filings:
            if filing.accession in options.accession:
                print(extract_report(config, client, archive, filing))
        return 0
    print(extract_company(config, client, archive, options.name, filings))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
