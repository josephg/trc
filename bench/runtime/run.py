#!/usr/bin/env python3
"""Builds the programs of this directory with derust and with rustc, and times them.

    run.py [options] DERUST[=LABEL].. [+VARIANT..]

A compiler `a/derust` is a path; options for it may follow after commas: `a/derust,-O,-C,opt=-div=label` (with a `=`
in them there must be a label). `,--std,real` is for an older one,
which has a library of its own by itself. A directory holds finished programs, one per source.
Variants of rustc: +O0 +O1 +O2 +O3 (as users get them), +O2c (with overflow checks, as derust has them), and so on;
+X:FLAGS=label passes any flags. With a single compiler: +O0 +O1c +O2c +O3c +O2 +O3 are added.

-k LAYOUTS  builds each program so many times, with an unused fn of another size in front, and takes them in turn.
            Where a loop lies relative to the lines of the cache changes some programs by up to 30 % at the same
            instructions. Without -k nothing is resolved, whatever the number of rounds.
-s SEED     takes the layouts of derust from `-Z layout-seed`, SEED and the next ones: they move every fn on its own
-n ROUNDS   default 5, and at least as many as there are layouts
-p A,B      only these programs     -c CPU     pins to it            -t TARGET
-b LABEL    what the others are compared with; default: the last of +O2c or +O2, or else the first compiler
-o FILE     writes all runs as JSON

Rounds are interleaved, one program at a time. All outputs must agree. Prints the time of each program (median in a
layout, mean over layouts), with `perf` also cycles and instructions, then each ratio with its 95 % interval
(tools/stats.py).
Linux: `q bench -- bench/runtime/run.py -c 2 -k 8 ..`
"""
import argparse
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
os.environ.setdefault("DERUST_CACHE", os.path.abspath(os.path.join(HERE, "../../target/std")))
sys.path.insert(0, os.path.join(HERE, "../../tools"))
import rustversion  # noqa: E402, F401  rustc of the version that we follow
import stats  # noqa: E402

DEFAULT_VARIANTS = ["+O0", "+O1c", "+O2c", "+O3c", "+O2", "+O3"]
MEASURES = {"ms": "user time, ms", "cyc": "cycles, millions", "ins": "instructions, millions"}


class Variant:
    """A compiler with options, or a directory with finished programs."""

    def __init__(self, text, target):
        self.target = ["--target", target] if target else []
        self.directory = None
        if text.startswith("+"):
            self.parse_rustc(text)
        else:
            self.parse_derust(text)

    def parse_rustc(self, text):
        name = text[1:]
        if ":" in name:
            flags, _, label = name.partition(":")[2].rpartition("=")
            self.label = label
            options = shlex.split(flags)
        else:
            name, _, label = name.partition("=")
            self.label = label or name
            options = ["-Copt-level=" + name[1]]
            if name.endswith("c"):
                options.append("-Coverflow-checks=on")
        self.command = ["rustc", "--edition", "2021", "-Awarnings", "-Cpanic=abort", *options, *self.target]

    def parse_derust(self, text):
        command, _, label = text.rpartition("=") if "=" in text else (text, "", "")
        self.label = label or "derust"
        self.command = command.split(",") + self.target
        self.command[0] = os.path.abspath(self.command[0])
        if os.path.isdir(self.command[0]):
            self.directory = self.command[0]


# ---- building ----

def padded(source, size):
    """The program with a fn in front that nobody calls. No compiler and no linker may leave it out."""
    lines = source.split("\n")
    first = next(i for i, line in enumerate(lines) if not line.startswith(("//!", "#![")))
    body = "std::ptr::write_volatile(x, 7); " * (size + 1)  # what is volatile is not folded into one
    pad = f'#[no_mangle] pub unsafe extern "C" fn pad_(x: *mut u32) {{ {body}}}'
    pad += " #[used] static KEEP_PAD: unsafe extern \"C\" fn(*mut u32) = pad_;"  # or else the linker drops it
    return "\n".join(lines[:first] + [pad] + lines[first:])


def build(program, variant, layouts, seed, directory):
    """The paths of the finished programs, one for each layout."""
    if variant.directory:
        return [os.path.join(variant.directory, program)]
    with open(f"{HERE}/{program}.rs") as f:
        source = f.read()
    seeded = seed is not None and variant.command[0] != "rustc"
    paths = []
    for layout in range(layouts):
        # Each in a directory of its own under the same name, as the name of a source can be in the program.
        place = f"{directory}/{program}.{variant.label}.{layout}"
        os.mkdir(place)
        with open(f"{place}/main.rs", "w") as f:
            f.write(padded(source, layout) if layouts > 1 and not seeded else source)
        place_of_fns = ["-Z", f"layout-seed={seed + layout}"] if seeded else []
        done = subprocess.run([*variant.command, *place_of_fns, "main.rs", "-o", "program"], cwd=place, capture_output=True, text=True,
                              env={**os.environ, "RUSTC_BOOTSTRAP": "1"} if seeded else None)  # `-Z`
        if done.returncode != 0:
            sys.exit(f"{program} {variant.label}: {done.stderr[:600]}")
        paths.append(f"{place}/program")
    need_different(paths, f"{program} {variant.label}")
    return paths


def need_different(paths, what):
    """Layouts with the same bytes are one layout: then -k would do nothing without anybody seeing it."""
    seen = set()
    for path in paths:
        with open(path, "rb") as f:
            seen.add(hashlib.sha256(f.read()).digest())
    if len(seen) < len(paths):
        sys.exit(f"{what}: only {len(seen)} different programs for {len(paths)} layouts")


# ---- running ----

class Runner:
    def __init__(self, args, directory):
        self.pin = ["taskset", "-c", args.cpu] if args.cpu else []
        self.wasm = ["wasmtime", "run"] if args.target and "wasm" in args.target else []
        self.counts = f"{directory}/perf"
        self.perf = bool(shutil.which("perf")) and not self.wasm

    def run(self, path):
        """(output, {measure: value})"""
        count = ["perf", "stat", "-x,", "-e", "instructions:u,cycles:u", "-o", self.counts] if self.perf else []
        process = subprocess.Popen([*self.pin, *count, *self.wasm, path], stdout=subprocess.PIPE)
        output = process.stdout.read()
        _, status, usage = os.wait4(process.pid, 0)
        if status:
            sys.exit(f"{path}: exit {status}")
        values = {"ms": usage.ru_utime * 1000}
        if self.perf:
            with open(self.counts) as f:
                text = f.read()
            for measure, name in [("ins", "instructions"), ("cyc", "cycles")]:
                values[measure] = int(re.search(rf"^(\d+),,{name}", text, re.M)[1]) / 1e6
        return output, values


def measure_program(program, variants, args, runner, directory):
    """{label: {measure: [layouts, each a list of runs]}}"""
    paths = {v.label: build(program, v, args.layouts, args.seed, directory) for v in variants}
    runs = {label: {m: [[] for _ in built] for m in MEASURES} for label, built in paths.items()}
    expected = None
    for round_ in range(max(args.rounds, args.layouts)):
        for label, built in paths.items():
            layout = round_ % len(built)
            output, values = runner.run(built[layout])
            expected = expected or output
            if output != expected:
                sys.exit(f"{program} {label}: wrong result {output} instead of {expected}")
            for measure, x in values.items():
                runs[label][measure][layout].append(max(x, 1e-3))
    return runs


# ---- report ----

def print_table(title, labels, rows):
    print(f"\n{title:26}" + "".join(f"{label[:32]:>34}" for label in labels))
    for name, cells in rows:
        print(f"{name:26}" + "".join(f"{cell:>34}" for cell in cells))


def report(results, labels, base, measures):
    for measure in measures:
        rows = []
        for program, runs in results.items():
            rows.append((program, [f"{stats.value(runs[label][measure]):.1f}" for label in labels]))
        print_table(MEASURES[measure], labels, rows)

        others = [label for label in labels if label != base]
        if not others:
            continue
        ratios = {label: [stats.compare(runs[label][measure], runs[base][measure]) for runs in results.values()]
                  for label in others}
        rows = [(program, [str_ratio(ratios[label][i]) for label in others]) for i, program in enumerate(results)]
        rows.append(("geometric mean", [str_ratio(stats.mean_ratio(ratios[label])) for label in others]))
        print_table(f"times {base}", others, rows)


def str_ratio(ratio):
    if ratio.error is None:
        return f"{ratio.ratio:.2f} (one layout)"
    low, high = ratio.interval()
    return f"{ratio.ratio:.2f} ({low:.2f}..{high:.2f}{'' if ratio.resolved() else ' unresolved'})"


def default_base(labels, variants):
    for label in ["O2c", "O2"]:
        if label in labels:
            return label
    return variants[0].label


def parse_arguments():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-n", dest="rounds", type=int, default=5)
    parser.add_argument("-k", dest="layouts", type=int, default=1)
    parser.add_argument("-s", dest="seed", type=int)
    parser.add_argument("-c", dest="cpu")
    parser.add_argument("-t", dest="target")
    parser.add_argument("-p", dest="programs")
    parser.add_argument("-b", dest="base")
    parser.add_argument("-o", dest="output")
    parser.add_argument("variants", nargs="+")
    return parser.parse_args()


def main():
    args = parse_arguments()
    names = args.variants if len(args.variants) > 1 else args.variants + DEFAULT_VARIANTS
    variants = [Variant(name, args.target) for name in names]
    labels = [v.label for v in variants]
    if len(set(labels)) < len(labels):
        sys.exit(f"two variants have the same label: {labels}")
    base = args.base or default_base(labels, variants)
    all_programs = sorted(f.removesuffix(".rs") for f in os.listdir(HERE) if f.endswith(".rs"))
    programs = args.programs.split(",") if args.programs else all_programs
    with tempfile.TemporaryDirectory() as directory:
        runner = Runner(args, directory)
        results = {p: measure_program(p, variants, args, runner, directory) for p in programs}
    report(results, labels, base, MEASURES if runner.perf else ["ms"])
    if args.output:
        with open(args.output, "w") as f:
            json.dump({"names": labels, "base": base, "runs": results}, f)


if __name__ == "__main__":
    main()
