#!/usr/bin/env python3
"""rustversion.py : prints the version of Rust that derust follows.

It stands in one place, the first line of core/src/lib/std.patch: the compiler says it with `-V`, tools/rusttests.py takes the
tests of that version, and scripts that compare with rustc import this file (bash: `. tools/rustversion.sh`), so that `rustc` and
`cargo` are of that version and not whatever the default of the machine is. $RUSTUP_TOOLCHAIN, if set, wins.
tools/newrust.py goes to a new version."""
import os
import pathlib
import sys

PATCH = pathlib.Path(__file__).resolve().parent.parent / "core/src/lib/std.patch"
RUSTUP = pathlib.Path(os.environ.get("RUSTUP_HOME", pathlib.Path.home() / ".rustup"))


def read(text):
    """(version, commit) from the text of std.patch."""
    _, version, commit, _ = text.split("\n", 1)[0].split(" ")
    return version, commit


VERSION, COMMIT = read(PATCH.read_text())


def toolchain(version):
    """The directory of that toolchain of rustup, or None."""
    return next(iter(sorted(RUSTUP.glob(f"toolchains/{version}-*"))), None)


def ask_by_number():
    """From here on `rustc` is VERSION, for this process and those it starts, and rustup fetches nothing."""
    os.environ["RUSTUP_AUTO_INSTALL"] = "0"
    if "RUSTUP_TOOLCHAIN" in os.environ:
        return
    if not toolchain(VERSION):
        sys.exit(f"rustversion.py: derust follows rustc {VERSION}, which is not installed here (set RUSTUP_TOOLCHAIN to compare with another one)")
    os.environ["RUSTUP_TOOLCHAIN"] = VERSION


if __name__ == "__main__":
    print(VERSION)
else:
    ask_by_number()
