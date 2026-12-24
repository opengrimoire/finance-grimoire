"""Commands of the pipeline. Run `python -m fg_pipeline --help`."""

import argparse
import logging
import sys

from fg_pipeline.accuracy import measure_company
from fg_pipeline.companies import load_companies, select
from fg_pipeline.config import load_config
from fg_pipeline.edgar import Archive
from fg_pipeline.market import load_market
from fg_pipeline.prices import load_splits, write_prices
from fg_pipeline.reference import write_reference
from fg_pipeline.run import download, extract, extract_one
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
    commands = parser.add_subparsers(dest="command", required=True)
    for name, text in (
        ("download", "check the companies against the SEC and download their reports"),
        ("extract", "turn the downloaded reports into Parquet files"),
        ("reference", "download the numbers that the SEC read from the same reports"),
        ("prices", "download the price files of the SEC and write the prices of the companies"),
        ("accuracy", "measure how often the numbers of older reports get the right place"),
        ("folder", "print the folder of the data"),
    ):
        command = commands.add_parser(name, help=text)
        command.add_argument("companies", nargs="*", help="names such as aapl. None means all.")
    extracting = commands.choices["extract"]
    extracting.add_argument("--accession", help="only this report, and do not join the company")
    options = parser.parse_args(arguments)

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(message)s", stream=sys.stderr)
    config = load_config()
    if options.command == "folder":
        print(config.data_dir)
        return 0
    client = Client(config)
    archive = Archive(config, client)
    companies = select(load_companies(), options.companies)
    if options.command == "download":
        for note in download(config, archive, companies):
            print(note)
        return 0
    if options.command == "reference":
        for company in companies:
            print(write_reference(config, archive, company))
        return 0
    if options.command == "prices":
        for note in write_prices(config, client, load_market(), load_splits(), companies):
            print(note)
        return 0
    if options.command == "accuracy":
        for company in companies:
            result = measure_company(config, client, archive, company)
            print(
                f"{company.id}: {result.right} right, {len(result.wrong)} wrong, {result.unmarked} unmarked, "
                f"{result.found} of {result.statement} numbers of the statements"
            )
            for place in result.wrong:
                print(f"  {place}")
        return 0
    if options.accession:
        if len(companies) != 1:
            parser.error("--accession needs exactly one company")
        print(extract_one(config, client, archive, companies[0], options.accession))
        return 0
    failures = extract(config, archive, companies, config.workers)
    for accession, error in failures.items():
        print(f"{accession}: {error}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
