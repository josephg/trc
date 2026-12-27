"""Is the borrow checker to be tested? It is off by default while it is written anew, see docs/research/borrowck.md; DERUST_BORROWCK turns it on, in the
compiler as well."""

import os
import sys

ON = os.environ.get("DERUST_BORROWCK", "no") not in ("no", "off", "")
# What only the borrow checker tells.
CODES = set("E0373 E0381 E0382 E0384 E0499 E0501 E0502 E0503 E0505 E0506 E0507 E0508 E0509 E0515 E0521 E0594 E0596 E0597 E0713 E0716".split())


def or_not_run():
    """Ends a test of the borrow checker where that is off."""
    if not ON:
        print("NOT RUN: the borrow checker is off by default while it is written anew; DERUST_BORROWCK=yes turns it on")
        sys.exit(0)
