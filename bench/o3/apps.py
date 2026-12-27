#!/usr/bin/env python3
"""Whole applications of crates.io: ordinary code, most of it not written for a benchmark. Linux.

    apps.py build DIR DERUST [-k SEEDS] [-p APP,..]    with derust -O and rustc -O3 (its `release` profile, codegen-units=1); with `busy`
    apps.py time DIR [-k SEEDS] [-p APP,..]            each task once with each seed, alone; with `quiet`; then suite.py report DIR
Everything lies in DIR. Dependencies are compiled once; the program itself, and so the place of all code, once for each seed.
"""
import argparse
import json
import os
import random
import shutil
import subprocess
import tarfile
import urllib.request
from pathlib import Path

import suite

APPS = {"ripgrep": ("16.0.0", "rg"), "jaq": ("2.2.0", "jaq"), "hexyl": ("0.16.0", "hexyl"), "xsv": ("0.13.0", "xsv"), "tokei": ("12.1.2", "tokei")}
TASKS = {  # name -> (app, arguments); {d}: DIR/data
    "rg-literal": ("ripgrep", ["-j1", "-c", "unsafe", "{d}/text"]),
    "rg-words": ("ripgrep", ["-j1", "-c", r"\bfn\s+\w+_\w+\(", "{d}/text"]),
    "rg-nocase": ("ripgrep", ["-j1", "-ci", "error|warning|panic", "{d}/text"]),
    "rg-lines": ("ripgrep", ["-j1", "-n", "return", "{d}/text"]),
    "jaq-sum": ("jaq", ["[.[] | select(.b > 500) | .a * 2] | add", "{d}/data.json"]),
    "jaq-print": ("jaq", [".", "{d}/data.json"]),
    "hexyl": ("hexyl", ["{d}/small"]),
    "xsv-stats": ("xsv", ["stats", "-j1", "{d}/data.csv"]),
    "xsv-sort": ("xsv", ["sort", "-s", "name", "{d}/data.csv"]),
    "tokei": ("tokei", ["{d}/tree"]),
}
WRAPPER = """#!/bin/bash
case " $* " in *" --print"*|*" -vV "*|*"--crate-name ___"*) exec rustc "$@";; esac
exec "$DERUST" "$@"
"""


def fetch(folder, app):
    version = APPS[app][0]
    source = folder / "src" / f"{app}-{version}"
    if not source.exists():
        archive = folder / f"{app}.crate"
        with urllib.request.urlopen(f"https://static.crates.io/crates/{app}/{app}-{version}.crate", timeout=60) as answer:
            archive.write_bytes(answer.read())
        with tarfile.open(archive) as tar:
            tar.extractall(folder / "src", filter="data")
    return source


def data(folder):
    d = folder / "data"
    if d.exists():
        return
    d.mkdir()
    chance = random.Random(1)
    library = Path(subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True).stdout.strip()) / "lib/rustlib/src/rust/library"
    if not library.exists():
        library = suite.ROOT / "core"
    sources = sorted(p for p in library.rglob("*.rs") if p.is_file())
    text = b"".join(p.read_bytes() for p in sources)
    (d / "text").write_bytes((text * (200_000_000 // len(text) + 1))[:200_000_000])
    (d / "small").write_bytes(text[:3_000_000])
    (d / "tree").mkdir()
    for i, p in enumerate(sources):
        (d / "tree" / f"{i}.rs").write_bytes(p.read_bytes())
    names = ["".join(chance.choices("abcdefghijklmnopqrstuvwxyz", k=chance.randint(3, 12))) for _ in range(5000)]
    rows = [{"a": i, "b": chance.randint(0, 1000), "name": chance.choice(names), "x": round(chance.random() * 100, 3), "l": [i % 7, i % 11]} for i in range(200_000)]
    (d / "data.json").write_text(json.dumps(rows))
    (d / "data.csv").write_text("a,b,name,x\n" + "".join(f"{r['a']},{r['b']},{r['name']},{r['x']}\n" for r in rows))


def build(args):
    folder = args.folder
    (folder / "src").mkdir(parents=True, exist_ok=True)
    wrapper = folder / "derust.sh"
    wrapper.write_text(WRAPPER)
    wrapper.chmod(0o755)
    data(folder)
    for app in args.apps:
        source = fetch(folder, app)
        for label in ["llvm3", "o1"]:
            env = {**os.environ, "CARGO_TARGET_DIR": str(folder / f"target-{label}"), "CARGO_PROFILE_RELEASE_DEBUG": "0", "CARGO_PROFILE_RELEASE_LTO": "off",
                   "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "1", "CARGO_PROFILE_RELEASE_OPT_LEVEL": "3", "CARGO_PROFILE_RELEASE_PANIC": "unwind", "RUSTC_BOOTSTRAP": "1"}
            if label == "o1":
                env.update(RUSTC=str(wrapper), DERUST=args.derust)
            binary = APPS[app][1]
            for seed in range(args.seeds):
                seeded = ["-Z", f"layout-seed={seed}"] if label == "o1" else [f"-Clink-arg=-Wl,--shuffle-sections=.text*={seed + 1}"]
                done = subprocess.run(["cargo", "rustc", "--release", "--bin", binary, "--", *seeded], cwd=source, env=env, capture_output=True, text=True)
                if done.returncode:
                    print(app, label, "\n".join([line for line in done.stderr.split("\n") if line.startswith("error")][:5]))
                    break
                for task, (of, _) in TASKS.items():
                    if of == app:
                        to = folder / task / f"{label}.{seed}"
                        to.mkdir(parents=True, exist_ok=True)
                        shutil.copy(folder / f"target-{label}" / "release" / binary, to / "program")


def time(args):
    todo = [(task, label, seed, [a.replace("{d}", str(args.folder / "data")) for a in arguments]) for task, (app, arguments) in TASKS.items() if app in args.apps
            for label in ["llvm3", "o1"] for seed in range(args.seeds) if (args.folder / task / f"{label}.{seed}" / "program").exists()]
    random.shuffle(todo)
    with open(args.folder / "runs.jsonl", "a") as log:
        for task, label, seed, arguments in todo:
            path = str(args.folder / task / f"{label}.{seed}" / "program")
            output, values = suite.run_undisturbed(path, arguments, "2", str(args.folder / "perf"))
            if values:
                log.write(json.dumps({"p": task, "c": label, "s": seed, "out": output, "v": values}) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", choices=["build", "time"])
    parser.add_argument("folder", type=Path)
    parser.add_argument("derust", nargs="?")
    parser.add_argument("-k", dest="seeds", type=int, default=5)
    parser.add_argument("-p", dest="apps", type=lambda x: x.split(","), default=list(APPS))
    args = parser.parse_args()
    args.folder = args.folder.resolve()
    {"build": build, "time": time}[args.what](args)


if __name__ == "__main__":
    main()
