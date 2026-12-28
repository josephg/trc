#!/usr/bin/env python3
"""Is a commit faster or slower than the baseline? Compile time, memory, the engine, edits, and how fast the compiled programs run.

    tools/compare.py [COMMIT [BASE]]     compares COMMIT (HEAD) with BASE (the tag `baseline`), about 20 minutes
        --quick                          only `files` and `crates`: about 3 minutes
        --only JOB,..                    only these: files crates programs engine edits run run-O, or a part of one, as `engine:bigtree`
        -v                               every number, not only those that changed
        -o FILE                          keeps all samples, as JSON
    tools/compare.py --show FILE [-v]    prints such a file again
    tools/compare.py --noise FILE..      writes tests/speed_baseline.tsv from comparisons of the baseline with itself

Both compilers are built and run on simbox, in turns, each job alone on the machine (`quiet`). Nothing is compared with a number of another day.
MORE and less: the medians differ by more than they do when nothing has changed. How much that is, for each number, is in
tests/speed_baseline.tsv, with what the baseline needed. All else is noise. NOT MEASURED: a build failed, with why.

What each job measures is in tools/comparerun.py. Units: ms, M (million instructions), MB (peak memory of the largest process, or size of a program).
"""
import argparse
import json
import math
import os
import re
import statistics
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOST = "simbox"
THERE = "~/src/derust"
KNOWN = f"{ROOT}/tests/speed_baseline.tsv"
INPUTS = os.path.expanduser("~/src/derust-results/benchmarks/baseline/inputs.tar.xz")  # crates and sources, as target/speed on simbox has them
QUICK = ["files", "crates"]
FLOOR = {"ms": 0.03, "M": 0.005, "MB": 0.02}  # less is never told
TINY = {"ms": 0.3, "M": 1, "MB": 1}  # differences smaller than that neither


def git(*words):
    return subprocess.run(["git", *words], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def build(new, base):
    """The paths there of both compilers. That of the baseline is kept, and built again only if the recipe of the builds has changed."""
    done = subprocess.run(["tools/leaf.sh", ",".join(dict.fromkeys([base, new]))], cwd=ROOT, env=dict(os.environ, DERUST_HOST=HOST), stdout=subprocess.PIPE, text=True)
    paths = re.findall(r"^pgo build (\S+)", done.stdout, re.M)
    if done.returncode != 0 or not paths:
        sys.exit(f"compare.py: the compilers are not built\n{done.stdout}")
    return paths[0], paths[-1]


def send():
    """The scripts of this folder, and once the inputs, which never change."""
    if subprocess.run(["ssh", HOST, f"test -d {THERE}/target/speed/src/bigtree"]).returncode != 0:
        with open(INPUTS, "rb") as f:
            subprocess.run(["ssh", HOST, f"mkdir -p {THERE}/target/speed && tar xJ -C {THERE}/target/speed"], stdin=f, check=True)
    tools = [f"tools/{x}.py" for x in ("comparerun", "manyfiles", "cutfile", "oneprocess", "rustversion", "stats")]
    packing = subprocess.run(["tar", "c", *tools, "bench/runtime", "bench/inputs", "core/src/lib/std.patch"], cwd=ROOT, env=dict(os.environ, COPYFILE_DISABLE="1"), stdout=subprocess.PIPE, check=True)
    subprocess.run(["ssh", HOST, f"mkdir -p {THERE}/target/speed/tree && tar x -C {THERE}/target/speed/tree"], input=packing.stdout, check=True)


def run_jobs(jobs, compilers):
    """All samples of these jobs. Each waits for its own turn on the machine."""
    found = {"samples": {}, "missing": {}}
    words = " ".join(f"{label}={path}" for label, path in compilers.items())
    for job in jobs:
        print(time.strftime("%H:%M:%S"), job, file=sys.stderr, flush=True)
        out = f"target/speed/{os.getpid()}.json"
        command = f"cd {THERE} && export TMPDIR=$PWD/target/tmp && TURN_NAME='compare {job}' ./quiet python3 target/speed/tree/tools/comparerun.py {job} {out} {words} >&2 && cat {out} && rm {out}"
        for _ in range(2):
            done = subprocess.run(["ssh", HOST, command], stdin=subprocess.DEVNULL, capture_output=True, text=True)
            if done.returncode == 0:
                break
            print(f"{job} has failed: {done.stderr[-800:]}", file=sys.stderr, flush=True)
        if done.returncode != 0:
            found["missing"][job] = f"the job has failed: {done.stderr[-800:]}"
            continue
        result = json.loads(done.stdout)
        found["samples"].update(result["samples"])
        found["missing"].update(result["missing"])
    return found


# ---- what it says ----


def read_known():
    if not os.path.exists(KNOWN):
        return {}
    with open(KNOWN) as f:
        rows = [line.rstrip("\n").split("\t") for line in f][1:]
    return {name: float(noise) / 100 for name, _, noise in rows}


def unit_of(name):
    return name.rpartition(" ")[2]


def is_real(name, old, new, known):
    """More than chance? A number without a known noise gets three times the floor."""
    unit = unit_of(name)
    limit = max(FLOOR.get(unit, 0.05), known.get(name, 3 * FLOOR.get(unit, 0.05)))
    return abs(new - old) > TINY.get(unit, 0) and abs(new - old) > limit * abs(old)


def report(found, everything):
    known = read_known()
    labels = found["labels"]
    changed = 0
    print(f"{'':48}" + "".join(f"{x:>12}" for x in labels) + f"{'change':>10}{'noise':>8}")
    for name, by_label in found["samples"].items():
        if any(x not in by_label for x in labels):
            continue  # it is in `missing`
        middle = [statistics.median(by_label[x]) for x in labels]
        old, new = middle[0], middle[-1]
        real = is_real(name, old, new, known)
        changed += real
        if real or everything:
            change = f"{100 * new / old - 100:+.1f}%" if old > 0 else "-"
            noise = f"{100 * known[name]:.1f}%" if name in known else "?"
            print(f"{name:48}" + "".join(f"{x:12.1f}" for x in middle) + f"{change:>10}{noise:>8}" + ("   MORE" if real and new > old else "   less" if real else ""))
    for name, why in found["missing"].items():
        print(f"NOT MEASURED {name}: {why}")
    print(f"{changed} of {len(found['samples'])} numbers changed by more than noise, {len(found['missing'])} not measured")
    summary(found, labels)


def summary(found, labels):
    """The geometric mean of the changes for each kind of number."""
    kinds = {}
    for name, by_label in found["samples"].items():
        kind = f"{name.split()[0] if name.split()[0] in ('cargo', 'engine', 'edit:', 'runs', 'bench') else 'one crate'}, {unit_of(name)}"
        if ": " in name and not name.startswith(("edit", "cargo")) or any(x not in by_label for x in labels):
            continue  # phases are parts of what counts already
        old, new = statistics.median(by_label[labels[0]]), statistics.median(by_label[labels[-1]])
        if old > 0 and new > 0:
            kinds.setdefault(kind, []).append(math.log(new / old))
    for kind, logs in sorted(kinds.items()):
        print(f"  {kind:24} {100 * math.exp(statistics.mean(logs)) - 100:+6.1f}% over {len(logs)}")


def write_noise(paths):
    """The baseline's medians, and the largest difference between any two sides that are the same compiler."""
    rows = {}
    for path in paths:
        with open(path) as f:
            samples = json.load(f)["samples"]
        for name, by_label in samples.items():
            middle = [statistics.median(x) for x in by_label.values()]
            noise = max(abs(x / y - 1) for x in middle for y in middle) if min(middle) > 0 else 1
            before = rows.get(name)
            rows[name] = (before[0] if before else middle[0], max(noise, before[1] if before else 0))
    with open(KNOWN, "w") as f:
        f.write("What\tbaseline, on simbox\tnoise %\n")
        f.writelines(f"{name}\t{value:.2f}\t{100 * noise:.1f}\n" for name, (value, noise) in rows.items())


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("commit", nargs="?", default="HEAD")
    parser.add_argument("base", nargs="?", default="baseline")
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--only")
    parser.add_argument("-v", action="store_true")
    parser.add_argument("-o", metavar="FILE")
    parser.add_argument("--show", metavar="FILE")
    parser.add_argument("--noise", nargs="+", metavar="FILE")
    parser.add_argument("--compilers", help="LABEL=PATH,.. on simbox instead of commits, the first is the base; for measuring noise")
    args = parser.parse_args()
    if args.noise:
        return write_noise(args.noise)
    if args.show:
        with open(args.show) as f:
            return report(json.load(f), args.v)
    wanted = args.only.split(",") if args.only else QUICK if args.quick else ["files", "crates", "programs", "engine", "edits", "run", "run-O"]
    every = subprocess.run([sys.executable, f"{ROOT}/tools/comparerun.py", "--jobs"], env=dict(os.environ, RUSTUP_TOOLCHAIN="none"), capture_output=True, text=True, check=True).stdout.split()
    jobs = [x for x in every if x in wanted or x.partition(":")[0] in wanted]
    unknown = [x for x in wanted if not any(x in (job, job.partition(":")[0]) for job in jobs)]
    if unknown:
        sys.exit(f"compare.py: no such job: {', '.join(unknown)}")
    if args.compilers:
        compilers, commits = dict(x.split("=", 1) for x in args.compilers.split(",")), None
    else:
        commits = [git("rev-parse", "--verify", f"{x}^{{commit}}") for x in (args.base, args.commit)]
        compilers = dict(zip(("base", "new"), build(commits[1], commits[0])))
    send()
    found = run_jobs(jobs, compilers)
    found.update(labels=list(compilers), commits=commits, compilers=compilers, host=HOST)
    if args.o:
        with open(args.o, "w") as f:
            json.dump(found, f)
    report(found, args.v)


if __name__ == "__main__":
    main()
