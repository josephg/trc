"""Is the borrow checker to be tested? It is off by default while it is written anew, see docs/research/borrowck.md; DERUST_BORROWCK turns it on, in the
compiler as well."""

import os
import sys

ON = os.environ.get("DERUST_BORROWCK", "no") not in ("no", "off", "")


def or_not_run():
    """Ends a test of the borrow checker where that is off."""
    if not ON:
        print("NOT RUN: the borrow checker is off by default while it is written anew; DERUST_BORROWCK=yes turns it on")
        sys.exit(0)
