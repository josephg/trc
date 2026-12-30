#!/usr/bin/env python3
"""Is this code faster or slower than the baseline? Compile time, memory, the engine, edits, and how fast the compiled programs run.

    tools/compare.py [COMMIT [BASE]]     compares COMMIT (the code as it is, also what is not committed) with BASE (the tag `baseline`)
        --quick                          only `files` and `crates`: about 4 minutes instead of 25, once the compilers are built
        --only JOB,..                    only these: files crates programs engine edits run run-O, or a part of one, as `engine:bigtree`
        -v                               every number, not only those that changed
        -o FILE                          keeps all samples, as JSON
        --again                          also what the queue has a result for already
        --background                     only when nobody else needs the machine
    tools/compare.py --rustc [COMMIT]    this code beside rustc of the version that we follow, and beside rustc at its fastest: programs, projects of many
                                         files and crates, built and checked, from nothing and after an edit. --write puts it into tests/speed_rustc.tsv
    tools/compare.py --show FILE [-v]    prints such a file again
    tools/compare.py --noise FILE..      writes tests/speed_baseline.tsv from comparisons of the baseline with itself

The jobs go through the queue (`q list`): it builds both compilers, profile `release`, and each job runs both in turns, alone on simbox. No
number is compared with one of another day.
MORE and less: the median and the best run both differ by more than they do when nothing has changed. How much that is, for each number, is in
tests/speed_baseline.tsv, with what the baseline needed. All else is noise. About 1 in 100 numbers is still marked by chance: believe what several say. NOT MEASURED: a build failed, with why.

What each job measures is in tools/comparerun.py. Units: ms, M (million instructions), MB (peak memory of the largest process, or size of a program).
"""
import argparse
import hashlib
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
THERE = "/scratch/derust/speed"
Q = os.environ.get("Q", os.path.expanduser("~/src/derust/queue/bin/q"))
KNOWN = f"{ROOT}/tests/speed_baseline.tsv"
INPUTS = os.path.expanduser("~/src/derust-results/benchmarks/baseline/inputs.tar.xz")  # crates and sources, as target/speed on simbox has them
QUICK = ["files", "crates"]
MOLD = "https://github.com/rui314/mold/releases/download/v3.1.0/mold-3.1.0-x86_64-linux.tar.gz"
MEASUREME = "12.0.3"
MOLD_IS = "9254744b9abdc64614d3a1fdd9b651344f5e41d2519e1a17dc41ff65a37bd76d"
BESIDE = f"{ROOT}/tests/speed_rustc.tsv"
FLOOR = {"ms": 0.03, "M": 0.005, "MB": 0.02}  # less is never told
TINY = {"ms": 0.3, "M": 1, "MB": 1}  # differences smaller than that neither


def send_inputs():
    """The crates and sources, once: they never change."""
    if subprocess.run(["ssh", HOST, f"test -d {THERE}/src/bigtree"]).returncode != 0:
        with open(INPUTS, "rb") as f:
            subprocess.run(["ssh", HOST, f"mkdir -p {THERE} && tar xJ -C {THERE}"], stdin=f, check=True)


def send_tools():
    """What the comparison with rustc needs besides, always the same: a fast linker, and the reader of rustc's profiles."""
    if subprocess.run(["ssh", HOST, f"test -x {THERE}/measureme/bin/summarize"]).returncode != 0:
        # Through the queue: to compile beside a benchmark of somebody else would spoil it.
        reader = f"RUSTFLAGS=--cap-lints=warn cargo install --locked --git https://github.com/rust-lang/measureme --tag {MEASUREME} summarize --root {THERE}/measureme"
        subprocess.run([Q, "test", "--on", HOST, "--cores", "4", "--name", "compare: reader of profiles", "--", reader], cwd=ROOT, check=True)
    if subprocess.run(["ssh", HOST, f"test -e {THERE}/mold/libexec/mold/ld"]).returncode == 0:
        return
    packed = subprocess.run(["curl", "-sSfL", MOLD], capture_output=True, check=True).stdout
    if hashlib.sha256(packed).hexdigest() != MOLD_IS:
        sys.exit(f"compare.py: {MOLD} is not the file that it was")
    subprocess.run(["ssh", HOST, f"mkdir -p {THERE}/mold && tar xz -C {THERE}/mold --strip-components 1"], input=packed, check=True)


def submit(job, sides, options, profile):
    """The number of the job in the queue. `sides`: {label: COMMIT, or a path on the machine}."""
    command, words = [Q, "bench", "--on", HOST, "--detach", "--limit", "20m", "--mem", "16G", "--name", f"compare {job}", *options], []
    for label, side in sides.items():
        if "/" in side:
            words.append(f"{label}={side}")
        else:
            command += ["--build", f"SIDE_{label}={side}:{profile}"]
            words.append(f"{label}=$SIDE_{label}")
    done = subprocess.run([*command, "--", f"python3 tools/comparerun.py {job.replace(' ', '+')} {' '.join(words)}"], cwd=ROOT, capture_output=True, text=True)
    number = re.match(r"#(\d+)", done.stdout)
    if not number:
        sys.exit(f"compare.py: the queue does not take {job}: {done.stdout}{done.stderr}")
    return number[1]


def run_jobs(jobs, sides, options, profile):
    """All samples of these jobs."""
    found = {"samples": {}, "missing": {}}
    numbers = {job: submit(job, sides, options, profile) for job in jobs}
    print(f"jobs {', '.join(numbers.values())} of the queue", file=sys.stderr, flush=True)
    for job, number in numbers.items():
        code = subprocess.run([Q, "wait", number], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode
        said = subprocess.run([Q, "log", number, "--out"], capture_output=True, text=True).stdout
        result = re.findall(r"^.*?RESULT (\{.*\})$", said, re.M)
        if code != 0 or not result:
            found["missing"][job] = f"the job has failed: q log {number}"
            continue
        result = json.loads(result[-1])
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
    """More than chance? A number without a known noise gets three times the floor. What disturbs a run only makes it slower, so the best runs must differ too."""
    unit = unit_of(name)
    limit = max(FLOOR.get(unit, 0.05), known.get(name, 3 * FLOOR.get(unit, 0.05)))

    def side(x, y):
        return 0 if abs(y - x) <= max(TINY.get(unit, 0), limit * abs(x)) else 1 if y > x else -1

    middle = side(statistics.median(old), statistics.median(new))
    return middle != 0 and middle == side(min(old), min(new))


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
        real = is_real(name, by_label[labels[0]], by_label[labels[-1]], known)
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


def beside_rustc(found, write):
    """Seconds of each side, and how many times as long as derust the others take."""
    sides = list(dict.fromkeys(side for by_side in found["samples"].values() for side in by_side))
    sides.sort(key=["derust", "derust, no loans", "rustc", "rustc fast", "rustc fast, lines"].index)
    lines = [["What", *(f"{x} s" for x in sides), *(f"{x} / derust" for x in sides[1:])]]
    for name, by_side in found["samples"].items():
        if not name.endswith(" ms") or name.endswith(" cpu ms"):
            continue
        middle = {side: statistics.median(runs) / 1000 for side, runs in by_side.items()}
        ours = middle.get("derust")
        lines.append([name[:-3], *(f"{middle[x]:.3f}" if x in middle else "-" for x in sides), *(f"{middle[x] / ours:.1f}" if ours and x in middle else "-" for x in sides[1:])])
    widths = [max(len(row[i]) for row in lines) for i in range(len(lines[0]))]
    for row in lines:
        print("  ".join(f"{x:<{w}}" if i == 0 else f"{x:>{w}}" for i, (x, w) in enumerate(zip(row, widths))))
    print("Both check borrows, but for `no loans`, where derust checks only moves. Of rustc's processor time its borrow checker is:")
    for name, by_side in found["samples"].items():
        if name.endswith(" %"):
            lines.append([name, f"{by_side['rustc'][0]:.1f}"])
            print(f"  {name[:-2]}: {by_side['rustc'][0]:.1f} %")
    for name, why in found["missing"].items():
        print(f"NOT MEASURED {name}: {why}")
    if write:
        with open(BESIDE, "w") as f:
            f.writelines("\t".join(row) + "\n" for row in lines)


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
    parser.add_argument("commit", nargs="?", default=".")
    parser.add_argument("base", nargs="?", default="baseline")
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--only")
    parser.add_argument("--rustc", action="store_true")
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--again", action="store_true")
    parser.add_argument("--background", action="store_true")
    parser.add_argument("-v", action="store_true")
    parser.add_argument("-o", metavar="FILE")
    parser.add_argument("--show", metavar="FILE")
    parser.add_argument("--noise", nargs="+", metavar="FILE")
    parser.add_argument("--compilers", help="LABEL=COMMIT,.. or LABEL=PATH, on simbox: other sides than these two, the first is the base")
    parser.add_argument("--profile", default="release", help="of the builds: `iter` is quicker to build, for instructions; what the baseline needed is of `release`")
    args = parser.parse_args()
    if args.noise:
        return write_noise(args.noise)
    if args.show:
        with open(args.show) as f:
            found = json.load(f)
        return beside_rustc(found, args.write) if "derust" in found["sides"] else report(found, args.v)
    wanted = args.only.split(",") if args.only else QUICK if args.quick else ["rustc"] if args.rustc else ["files", "crates", "programs", "engine", "edits", "run", "run-O"]
    every = subprocess.run([sys.executable, f"{ROOT}/tools/comparerun.py", "--jobs"], env=dict(os.environ, RUSTUP_TOOLCHAIN="none"), capture_output=True, text=True, check=True).stdout.splitlines()
    jobs = [x for x in every if x in wanted or x.partition(":")[0] in wanted]
    unknown = [x for x in wanted if not any(x in (job, job.partition(":")[0]) for job in jobs)]
    if unknown:
        sys.exit(f"compare.py: no such job: {', '.join(unknown)}")
    if args.rustc:
        send_tools()
    sides = dict(x.split("=", 1) for x in args.compilers.split(",")) if args.compilers else {"derust": args.commit} if args.rustc else {"base": args.base, "new": args.commit}
    send_inputs()
    found = run_jobs(jobs, sides, [x for x in ("--again", "--background") if getattr(args, x[2:])], args.profile)
    found.update(labels=list(sides), sides=sides, host=HOST)
    if args.o:
        with open(args.o, "w") as f:
            json.dump(found, f)
    if args.rustc:
        return beside_rustc(found, args.write)
    report(found, args.v)


if __name__ == "__main__":
    main()
