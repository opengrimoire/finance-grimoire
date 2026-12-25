"""Starts the pipeline with `python -I run.py`, so no downloaded file can replace a module."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "src"))

from fg_pipeline.__main__ import main

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
