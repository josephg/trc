#!/usr/bin/env python3
"""rusttests.py [VERSION] : the tests of one version of rustc, in a folder of their own; prints the folder.

VERSION is a tag or commit in the checkout of rustc (default: the version that derust follows,
tools/rustversion.py). The checkout is only read: `git archive` takes the files out of its history. The folder is
target/rustc-tests/VERSION of the main checkout of derust; if it is there nothing is done.
A copy of derust without git, as on the test machines, takes those in target/upstream/rust-VERSION of ~/src/derust, which
somebody has sent there: rsync -a $(tools/rusttests.py VERSION)/ HOST:src/derust/target/upstream/rust-VERSION/
The checkout is $RUSTC_CHECKOUT, ~/3rdparty/rust, or target/rust-VERSION.git, a clone of that version alone, which
tools/newrust.py makes: the first of these that has VERSION."""

import os
import subprocess
import sys
import tarfile
import tempfile

from rustversion import VERSION

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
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


def own_clone(version):
    return os.path.join(ROOT, "target", f"rust-{version}.git")


def find_checkout(version):
    """The first checkout that has `version`, or None."""
    places = [os.environ.get("RUSTC_CHECKOUT"), os.path.expanduser("~/3rdparty/rust"), own_clone(version),
              os.path.join(main_checkout(), "target", f"rust-{version}.git")]
    for place in places:
        if place and os.path.isdir(place):
            command = ["git", "-C", place, "cat-file", "-e", version + "^{commit}"]
            if subprocess.run(command, stderr=subprocess.DEVNULL).returncode == 0:
                return place
    return None


def checkout(version):
    return find_checkout(version) or sys.exit(f"no checkout of rustc has {version}: tools/newrust.py {version}")


def optional_parts(version):
    """The folders for other compilers, which upstream.py can run too."""
    names = ["compiler/rustc_codegen_cranelift/example", "compiler/rustc_codegen_gcc/tests/run"]
    command = ["git", "-C", checkout(version), "ls-tree", "-d", "--name-only", version, *names]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout.split()


def extract(version, folder):
    """Fills `folder`, which appears only when it is complete."""
    parent = os.path.dirname(folder)
    os.makedirs(parent, exist_ok=True)
    unfinished = tempfile.mkdtemp(prefix="unfinished-", dir=parent)
    command = ["git", "-C", checkout(version), "archive", version, *PARTS, *optional_parts(version)]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as archive:
        with tarfile.open(fileobj=archive.stdout, mode="r|") as files:
            files.extractall(unfinished, filter="tar")
    if archive.returncode:
        sys.exit(f"rusttests.py: git archive of {version} failed")
    os.chmod(unfinished, 0o755)
    os.rename(unfinished, folder)


def main():
    version = sys.argv[1] if len(sys.argv) > 1 else VERSION
    sent = os.path.expanduser(f"~/src/derust/target/upstream/rust-{version}")
    if not os.path.exists(os.path.join(ROOT, ".git")):
        print(sent if os.path.isdir(sent) else sys.exit(f"rusttests.py: this is no git checkout, and there is no {sent}; from a checkout: rsync -a $(tools/rusttests.py {version})/ HOST:src/derust/target/upstream/rust-{version}/"))
        return
    folder = os.path.join(main_checkout(), "target/rustc-tests", version)
    if not os.path.isdir(folder):
        extract(version, folder)
    print(folder)


if __name__ == "__main__":
    main()
