"""Allow `python3 -m sim` execution."""

import sys

from .cli import main

if __name__ == "__main__":
    raise SystemExit(main())
