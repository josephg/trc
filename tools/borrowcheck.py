"""Is there a borrow checker to be tested? Not since the first one was deleted on 28 December 2026. Its tests have the verdicts of rustc and wait for the
next one: then ON becomes True."""

import re
import sys

ON = False
# What only the borrow checker tells.
CODES = set("E0373 E0381 E0382 E0384 E0499 E0501 E0502 E0503 E0505 E0506 E0507 E0508 E0509 E0515 E0521 E0594 E0596 E0597 E0713 E0716".split())


def alone_tells(said):
    """Is each error that rustc has `said` one that only the borrow checker tells, and is there none?"""
    errors = re.findall(r"^error(?:\[(E\d+)\])?: (?!aborting|could not compile)(.*)", said, re.M)
    without_code = "captured variable cannot escape", "lifetime may not live long enough"
    return not ON and bool(errors) and all(code in CODES or text.startswith(without_code) for code, text in errors)


def or_not_run():
    """Ends a test of the borrow checker where there is none."""
    if not ON:
        print("NOT RUN: derust has no borrow checker for now")
        sys.exit(0)
