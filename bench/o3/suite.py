#!/usr/bin/env python3
"""How fast are the programs of several compilers? One sample is one compilation with a seed of its own, run once.

    suite.py build OUT [-j JOBS] [-k SEEDS] [-p PROGRAM,..] LABEL..    all in parallel: call it with `busy`
    suite.py time OUT [-c CPU,..] [-k SEEDS] [-p PROGRAM,..] [LABEL..]  one on each CPU: call it with `quiet`; adds to OUT/runs.jsonl
    suite.py report OUT [-b LABEL] [-m cyc|ins|ms] [LABEL..]           ratios with their 95 % intervals
    suite.py list

Where code lies changes how fast it is, so N runs of one program are one sample and not N (docs/research/layout-noise.md).
The seed moves every fn: `-Z layout-seed` for derust, `--shuffle-sections` of lld for the others. The stack and the heap move
with each run, as Linux places them at random. Runs of all compilers and seeds are in random order.

LABEL is one of COMPILERS below, or NAME=PATH,OPTION,.. for a derust, or for a rustc if PATH is `rustc`; within
-Cllvm-args a `+` stands for a space and a `:` for a comma.
SURVEY in the environment: where `tools/survey.py fetch` has put the programs of others.
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
import queue
import random
import re
import statistics
import subprocess
import sys
import threading
import time as clock
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import stats  # noqa: E402
import survey  # noqa: E402

SURVEY = Path(os.environ.get("SURVEY", ROOT / "target/survey"))
EVENTS = {"ins": "instructions:u", "cyc": "cycles:u", "miss": "branch-misses:u"}
SECONDS = 60
OTHERS = 0.5  # CPUs that others may use while a program runs that must be alone
TRIES = 4
# These depend on the cache that all cores share, so they run alone. With five others beside them they took 3 to 125 %
# more cycles; the rest took the same to 1 % (Ryzen 7 5800X, 27 Dec 2026).
ALONE = {"bedcov", "binarytrees-3", "binarytrees-5", "fasta-1", "hash", "list", "matmul-plb", "merkletrees", "nsieve",
         "primes", "print", "sort", "vec_map", "vec_sort", "vec_tree"}


def programs():
    """name -> (source, arguments, kind). `own`: ours, small and written to show one thing; `tuned`: somebody made it
    fast; `plain`: written without much thought about speed."""
    found = {}
    for path in sorted((ROOT / "bench/runtime").glob("*.rs")) + sorted((ROOT / "bench/runtime/unseen").glob("*.rs")):
        found[path.stem] = (path, [], "own")
    tuned = {"fannkuch", "nbody", "spectral-norm", "fasta-6", "binarytrees-5", "matmul-iter", "sudoku", "nsieve"}
    for name, (source, arguments) in survey.PROGRAMS.items():
        arguments = [a.replace("{src}", str(SURVEY / "src")) for a in arguments]
        name_here = name + "-plb" if name in found else name
        found[name_here] = (SURVEY / "src" / source, arguments, "tuned" if name in tuned else "plain")
    return found


NIGHTLY = ["rustc", "+nightly", "-Ccodegen-units=1"]
COMPILERS = {
    "llvm2": [*NIGHTLY, "-Copt-level=2"],
    "llvm3": [*NIGHTLY, "-Copt-level=3"],
    "llvm3n": [*NIGHTLY, "-Copt-level=3", "-Ctarget-cpu=native"],
    "llvm1": [*NIGHTLY, "-Copt-level=1"],
    "llvm3novec": [*NIGHTLY, "-Copt-level=3", "-Cno-vectorize-loops", "-Cno-vectorize-slp"],
    "gcc3": [*NIGHTLY, "-Copt-level=3", "-Zcodegen-backend=gcc"],
    "gcc3n": [*NIGHTLY, "-Copt-level=3", "-Zcodegen-backend=gcc", "-Ctarget-cpu=native"],
    "clif": [*NIGHTLY, "-Copt-level=3", "-Zcodegen-backend=cranelift"],
}


def compiler(label):
    """(label, command, is it rustc)"""
    if "=" in label:
        label, _, command = label.partition("=")
        command = [c.replace("+", " ").replace(":", ",") if c.startswith("-Cllvm-args") else c for c in command.split(",")]
        return label, command, command[0] == "rustc"
    return label, COMPILERS[label], True


def compile_one(out, name, source, label, command, is_rustc, seed):
    folder = out / name / f"{label}.{seed}"
    folder.mkdir(parents=True, exist_ok=True)
    seeded = [f"-Clink-arg=-Wl,--shuffle-sections=.text*={seed + 1}"] if is_rustc else ["-Z", f"layout-seed={seed}"]
    text = source.read_text()
    if "use utils::notify;" in text:  # a crate that tells a server about the times
        source = folder / "main.rs"
        source.write_text(text.replace("use utils::notify;", survey.NOTIFY))
    done = subprocess.run([*command, *seeded, "--edition", "2021", "-Awarnings", str(source), "-o", "program"], cwd=folder,
                          capture_output=True, text=True, env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
    if done.returncode:
        (folder / "program").unlink(missing_ok=True)
        return f"{name} {label}: {survey.first_error(done.stderr)}"
    return None


def build(args):
    chosen = pick(args)
    jobs = [(args.out, name, source, *compiler(label), seed)
            for name, (source, _, _) in chosen.items() for label in args.labels for seed in range(args.seeds)]
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        errors = {e for e in pool.map(lambda job: compile_one(*job), jobs) if e}
    print("\n".join(sorted(errors)))
    check_seeds(args.out, chosen, [compiler(label)[0] for label in args.labels], args.seeds)


def check_seeds(out, chosen, labels, seeds):
    """Seeds that give the same bytes are one sample."""
    for name in chosen:
        for label in labels:
            built = [p for seed in range(seeds) if (p := out / name / f"{label}.{seed}" / "program").exists()]
            different = {hashlib.sha256(p.read_bytes()).digest() for p in built}
            if len(different) < len(built):
                print(f"{name} {label}: only {len(different)} different programs for {len(built)} seeds")


def pick(args):
    every = programs()
    return {n: every[n] for n in args.programs.split(",")} if args.programs else every


def run(path, arguments, cpu, counts):
    events = ",".join(EVENTS.values())
    try:
        done = subprocess.run(["taskset", "-c", cpu, "perf", "stat", "-x,", "-e", events + ",task-clock:u", "-o", counts, path, *arguments],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=SECONDS)
    except subprocess.TimeoutExpired:
        return None, None
    text = Path(counts).read_text()
    values = {key: int(re.search(rf"^(\d+),,{event}", text, re.M)[1]) for key, event in EVENTS.items()}
    values["ms"] = float(re.search(r"^([\d.]+),[^,]*,task-clock", text, re.M)[1])
    return hashlib.sha256(done.stdout + b"%d" % done.returncode).hexdigest()[:16], values


def cpu_seconds():
    """What all processes have used so far."""
    user, nice, system = Path("/proc/stat").read_text().split("\n")[0].split()[1:4]
    return (int(user) + int(nice) + int(system)) / os.sysconf("SC_CLK_TCK")


def run_undisturbed(path, arguments, cpu, counts):
    """Again if others were at work meanwhile: `quiet` only keeps out those who ask for it."""
    for _ in range(TRIES):
        before, start = cpu_seconds(), clock.monotonic()
        output, values = run(path, arguments, cpu, counts)
        elapsed = clock.monotonic() - start
        others = cpu_seconds() - before - elapsed
        if others <= max(OTHERS * elapsed, 0.15):
            return output, values
        clock.sleep(1)
    print(f"{path}: others were at work, {others / elapsed:.1f} CPUs; not counted")
    return output, None


def time(args):
    everything = pick(args)
    labels = [label.partition("=")[0] for label in args.labels]
    todo = []
    for name, (_, arguments, _) in everything.items():
        for path in sorted((args.out / name).glob("*/program")):
            label, _, seed = path.parent.name.rpartition(".")
            if (not labels or label in labels) and int(seed) < args.seeds:
                todo.append((name, label, int(seed), str(path), arguments))
    random.shuffle(todo)
    cpus, lock = queue.SimpleQueue(), threading.Lock()
    for cpu in args.cpu.split(","):
        cpus.put(cpu)

    def one(job, run=run):
        name, label, seed, path, arguments = job
        cpu = cpus.get()
        output, values = run(path, arguments, cpu, str(args.out / f"perf.{os.getpid()}.{cpu}"))
        cpus.put(cpu)
        if values is None and output is not None:
            return
        with lock:
            log.write(json.dumps({"p": name, "c": label, "s": seed, "out": output, "v": values}) + "\n")
            log.flush()

    with open(args.out / "runs.jsonl", "a") as log, concurrent.futures.ThreadPoolExecutor(cpus.qsize()) as pool:
        list(pool.map(one, [job for job in todo if job[0] not in ALONE]))
        for job in todo:
            if job[0] in ALONE:
                one(job, run_undisturbed)
    print(len(todo), "runs")


def load(out):
    """program -> compiler -> seed -> list of runs; outputs beside it"""
    runs, outputs = {}, {}
    for line in (out / "runs.jsonl").read_text().splitlines():
        r = json.loads(line)
        if r["v"] is None:
            print(f"{r['p']} {r['c']}.{r['s']}: did not end")
            continue
        runs.setdefault(r["p"], {}).setdefault(r["c"], {}).setdefault(r["s"], []).append(r["v"])
        outputs.setdefault(r["p"], {}).setdefault(r["out"], set()).add(r["c"])
    return runs, outputs


def report(args):
    runs, outputs = load(args.out)
    labels = args.labels or sorted({c for p in runs.values() for c in p} - {args.base})
    for name, by_output in outputs.items():
        if len(by_output) > 1:
            print(f"DIFFERENT OUTPUT of {name}:", [sorted(c) for c in by_output.values()])
            right = next((c for c in by_output.values() if args.base in c), set())
            for label in [c for c in runs[name] if c not in right]:
                del runs[name][label]  # what is wrong is not fast
    kinds = {name: kind for name, (_, _, kind) in programs().items()}
    ratios = {}
    print(f"{args.measure}, times {args.base}; ~ marks what is not resolved\n{'':18}{'kind':7}{'ms':>7}" + "".join(f"{label:>20}" for label in labels))
    for name in sorted(runs, key=lambda n: (kinds.get(n, "app"), n)):
        samples = {c: [[r[args.measure] for r in seed] for seed in seeds.values()] for c, seeds in runs[name].items()}
        if args.base not in samples:
            continue
        base_ms = statistics.median(r["ms"] for seed in runs[name][args.base].values() for r in seed)
        cells = []
        for label in labels:
            if label not in samples:
                cells.append(f"{'-':>20}")
                continue
            ratio = stats.compare(samples[label], samples[args.base])
            ratios.setdefault(label, {})[name] = ratio
            cells.append(f"{show(ratio):>20}")
        print(f"{name:18}{kinds.get(name, 'app'):7}{base_ms:7.0f}" + "".join(cells))
    for kind in ["own", "tuned", "plain", "app", None]:
        cells = []
        for label in labels:
            of_kind = [r for n, r in ratios.get(label, {}).items() if kind is None or kinds.get(n, "app") == kind]
            cells.append(f"{show(stats.mean_ratio(of_kind)) if of_kind else '-':>20}")
        print(f"{'MEAN ' + (kind or 'all'):32}" + "".join(cells))


def show(ratio):
    if ratio.error is None:
        return f"{ratio.ratio:.2f} ?"
    low, high = ratio.interval()
    return f"{ratio.ratio:.2f} {low:.2f}-{high:.2f}{' ' if ratio.resolved() else '~'}"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", choices=["build", "time", "report", "list"])
    parser.add_argument("out", type=Path, nargs="?")
    parser.add_argument("labels", nargs="*")
    parser.add_argument("-j", dest="jobs", type=int, default=8)
    parser.add_argument("-k", dest="seeds", type=int, default=8)
    parser.add_argument("-p", dest="programs")
    parser.add_argument("-c", dest="cpu", default="1,2,3,4,5,6")
    parser.add_argument("-b", dest="base", default="llvm3")
    parser.add_argument("-m", dest="measure", default="cyc")
    args = parser.parse_intermixed_args()
    if args.what == "list":
        for name, (source, arguments, kind) in programs().items():
            print(f"{name:18}{kind:7}{source} {' '.join(arguments)}")
        return
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    {"build": build, "time": time, "report": report}[args.what](args)


if __name__ == "__main__":
    main()
