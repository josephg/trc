#!/usr/bin/env python3
"""rusttests.py [VERSION] : the tests of one version of rustc, in a folder of their own; prints the folder.

VERSION is a tag or commit in the checkout of rustc (default: 1.100.1, the version of our library and of the
installed rustc). The checkout is only read: `git archive` takes the files out of its history. The folder is
target/rustc-tests/VERSION of the main checkout of derust; if it is there nothing is done.
The checkout is ~/3rdparty/rust, or $RUSTC_CHECKOUT."""

import os
import subprocess
import sys
import tarfile
import tempfile

VERSION = "1.100.1"
CHECKOUT = os.environ.get("RUSTC_CHECKOUT", os.path.expanduser("~/3rdparty/rust"))
# What tools/upstream.py reads.
PARTS = [
    "tests/ui",
    "tests/crashes",
    "tests/auxiliary/rust_test_helpers.c",
    "tests/auxiliary/minisimd.rs",
    "tests/auxiliary/minicore.rs",
    "compiler/rustc_feature/src",
    "library/core/src/lib.rs",
    "library/alloc/src/lib.rs",
    "library/std/src/lib.rs",
    "src/tools/miri/tests",
    "LICENSE-APACHE",
    "LICENSE-MIT",
    "COPYRIGHT",
]


def main_checkout():
    """The folder of the main checkout, also from a worktree."""
    here = os.path.dirname(os.path.abspath(__file__))
    command = ["git", "-C", here, "rev-parse", "--path-format=absolute", "--git-common-dir"]
    return os.path.dirname(subprocess.run(command, capture_output=True, text=True, check=True).stdout.strip())


def optional_parts(version):
    """The folders for other compilers, which upstream.py can run too."""
    names = ["compiler/rustc_codegen_cranelift/example", "compiler/rustc_codegen_gcc/tests/run"]
    command = ["git", "-C", CHECKOUT, "ls-tree", "-d", "--name-only", version, *names]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout.split()


def extract(version, folder):
    """Fills `folder`, which appears only when it is complete."""
    parent = os.path.dirname(folder)
    os.makedirs(parent, exist_ok=True)
    unfinished = tempfile.mkdtemp(prefix="unfinished-", dir=parent)
    command = ["git", "-C", CHECKOUT, "archive", version, *PARTS, *optional_parts(version)]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as archive:
        with tarfile.open(fileobj=archive.stdout, mode="r|") as files:
            files.extractall(unfinished, filter="tar")
    if archive.returncode:
        sys.exit(f"rusttests.py: git archive of {version} failed")
    os.chmod(unfinished, 0o755)
    os.rename(unfinished, folder)


def main():
    version = sys.argv[1] if len(sys.argv) > 1 else VERSION
    folder = os.path.join(main_checkout(), "target/rustc-tests", version)
    if not os.path.isdir(folder):
        extract(version, folder)
    print(folder)


if __name__ == "__main__":
    main()
