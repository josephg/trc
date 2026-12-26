#!/usr/bin/env python3
"""Builds the program tests/bigtree with derust: about 40 large crates of others with their features, 285 with those they need.

    tools/bigtree.py COMPILER [-j N]   cargo builds it with COMPILER (or `rustc`), and it must print tests/bigtree/expected.txt
    tools/bigtree.py --send HOST       copies the sources from this machine's registry to target/cargo-home of HOST

Nothing is fetched: cargo is offline and takes the crates from $CARGO_HOME. realcrates.py --trees builds more crates, but without
their features, so that it sees little of tokio, for one.
"""
import argparse
import difflib
import glob
import os
import re
import subprocess
import sys
import tempfile
import tomllib
import rustversion  # rustc of the version that we follow

os.environ.setdefault("DERUST_STRICT", "1")  # a crash that is caught is a crash

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROJECT = os.path.join(ROOT, "tests/bigtree")
CARGO_HOME = os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo"))
SECONDS = 400


def packages():
    """(name, version) of each crate that the lock file names, but the program itself."""
    with open(f"{PROJECT}/Cargo.lock", "rb") as f:
        return [(p["name"], p["version"]) for p in tomllib.load(f)["package"] if "source" in p]


def index_file(name):
    """Where the index has what is known of a crate."""
    if len(name) <= 3:
        return f"{len(name)}/{name if len(name) < 3 else name[0] + '/' + name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def send(host):
    registry = f"{CARGO_HOME}/registry"
    source = os.path.basename(next(iter(glob.glob(f"{registry}/cache/index.crates.io-*"))))
    files = [f"index/{source}/config.json"]
    for name, version in packages():
        files += [f"cache/{source}/{name}-{version}.crate", f"index/{source}/.cache/{index_file(name)}"]
    missing = [f for f in files if not os.path.exists(f"{registry}/{f}")]
    if missing:
        sys.exit(f"this registry does not have {', '.join(missing[:5])}")
    target = f"{host}:src/derust/target/cargo-home/registry/"
    return subprocess.run(["rsync", "-a", "--files-from=-", f"{registry}/", target], input="\n".join(files), text=True).returncode


def build(compiler, jobs, directory):
    environment = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_TERM_COLOR="never", CARGO_INCREMENTAL="0", RUSTC=compiler)
    command = ["cargo", "build", "--keep-going", "--locked", "-j", str(jobs), "--manifest-path", f"{PROJECT}/Cargo.toml", "--target-dir", directory]
    done = subprocess.run(command, env=environment, capture_output=True, text=True, errors="replace", timeout=SECONDS)
    if done.returncode != 0:
        lines = done.stderr.splitlines()
        # Each error with its place, of all crates.
        errors = [i for i, line in enumerate(lines) if line.startswith("error")]
        shown = [line for i in errors for line in lines[i:i + 2] if line] or lines[-12:]
        # How the compiler ended stands behind its whole command, where a report cuts the line off.
        ends = [m[1] for m in re.finditer(r"didn't exit successfully: `.*` \((.*)\)", done.stderr)]
        sys.exit("\n".join([f"FAIL bigtree: it does not build ({'; '.join(ends)})", *shown[:60]]))


def run(directory):
    done = subprocess.run([f"{directory}/debug/bigtree"], capture_output=True, text=True, errors="replace", timeout=60)
    with open(f"{PROJECT}/expected.txt") as f:
        expected = f.read()
    if done.returncode != 0 or done.stdout != expected:
        different = difflib.unified_diff(expected.splitlines(), done.stdout.splitlines(), "expected", "printed", lineterm="", n=0)
        sys.exit("\n".join([f"FAIL bigtree: exit {done.returncode}", *different, done.stderr[-800:]]))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler", nargs="?")
    parser.add_argument("-j", type=int, default=8)
    parser.add_argument("--send", metavar="HOST")
    args = parser.parse_args()
    if args.send:
        return send(args.send)
    if not args.compiler:
        parser.error("which compiler?")
    compiler = args.compiler if args.compiler == "rustc" else os.path.abspath(args.compiler)
    with tempfile.TemporaryDirectory(prefix="bigtree") as directory:
        build(compiler, args.j, directory)
        run(directory)
    print(f"bigtree: {len(packages())} crates, and the program prints what it must")


if __name__ == "__main__":
    sys.exit(main())
