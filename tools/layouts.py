#!/usr/bin/env python3
"""Compares two builds of the compiler over several orders of its own fns.

    tools/layouts.py build SRC OUT          PGO build of the tree SRC into OUT, linked in ORDERS random orders: OUT/order.1 ..
    tools/layouts.py times OLD NEW FILE..   compile times of FILEs with both, OLD and NEW being such OUTs
    tools/layouts.py phases OUT FILE        the alarm: which phases of compiling FILE depend on the order, at -j 1 and -j 8

Where a fn happens to lie changes compile time by 1 to 2 %, so one binary per side cannot show a difference as small as that.
There is one training and one compilation per side; only the last step, linking, is done once per order, with the same objects.
Linux only: it uses `--shuffle-sections` of the linker that rustc brings. That alone moves only cold fns: hot ones are sorted by the
call graph of the PGO profile, which has to be turned off. `times` refuses builds whose fns did not move.

All is compiled with the real library, also by an OLD from before it was the default.

`times` prints the difference with its 95 % interval (tools/stats.py).
"""
import os
import re
import resource
import subprocess
import sys
import tempfile
import time

import stats
import rustversion  # rustc of the version that we follow

ORDERS = 8
RUNS = 2
RUNS_OF_PHASES = 12
PAUSE = 0.03  # s before each run: see "The clock" in docs/EXPERIMENTS.md
ALARM = 5  # % between the best and the worst order
MODES = [["--std", "real", "-j", "1"], ["--std", "real", "-j", "1", "-O"]]
HERE = os.path.dirname(os.path.abspath(__file__))
os.environ.setdefault("DERUST_CACHE", os.path.abspath(os.path.join(HERE, "../target/std")))
WRAPPER_OUTPUT = "DERUST_LAYOUTS_OUT"


# ---- building: this script is also the linker that cargo calls ----

def build(source, out):
    """Calls tools/pgo.sh of SOURCE with this script as the linker."""
    out = os.path.abspath(out)
    os.makedirs(out, exist_ok=True)
    host = re.search(r"^host: (.*)$", subprocess.check_output(["rustc", "-vV"], text=True), re.M)[1]
    linker = f"CARGO_TARGET_{host.upper().replace('-', '_')}_LINKER"
    environment = {**os.environ, linker: os.path.abspath(__file__), WRAPPER_OUTPUT: out}
    code = subprocess.run([os.path.join(source, "tools/pgo.sh"), "--out", out], env=environment).returncode
    missing = [n for n in range(1, ORDERS + 1) if not os.path.exists(order(out, n))]
    if code or missing:
        sys.exit(f"layouts.py: pgo.sh ended with {code}, orders that were not made: {missing}")
    check_moved(out)
    print(f"{ORDERS} orders in {out}")


def order(out, number):
    return os.path.join(out, f"order.{number}")


def places(binary):
    """The address of each fn."""
    lines = subprocess.check_output(["nm", binary], text=True).splitlines()
    return {name: address for address, kind, name in (line.split(None, 2) for line in lines if not line.startswith(" ")) if kind in "tT"}


def check_moved(out):
    """Ends the script if orders have more than a tenth of their fns at the same place."""
    first = places(order(out, 1))
    for number in range(2, ORDERS + 1):
        other = places(order(out, number))
        same = sum(other.get(name) == address for name, address in first.items())
        if same > len(first) / 10:
            sys.exit(f"layouts.py: {same} of {len(first)} fns are at the same place in orders 1 and {number} of {out}: these are not different layouts")


def link(arguments, out):
    """Links as asked, and the compiler of the last stage once more in each order."""
    code = subprocess.run(["cc", *arguments]).returncode
    result = arguments[arguments.index("-o") + 1] if "-o" in arguments else ""
    if code or not re.search(r"/use/release/.*/derust(-[0-9a-f]+)?$", result):
        return code
    for number in range(1, ORDERS + 1):
        shuffled = list(arguments)
        shuffled[shuffled.index("-o") + 1] = order(out, number)
        shuffled += ["-Wl,--call-graph-profile-sort=none", f"-Wl,--shuffle-sections=.text*={number}"]
        code = code or subprocess.run(["cc", *shuffled]).returncode
    return code


# ---- timing ----

def user_time(command):
    """User and system time of a command in ms."""
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    subprocess.run(command, check=True, stdout=subprocess.DEVNULL)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return 1000 * (after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime)


def measure(sides, options, source, output):
    """Per side a list of orders, each a list of runs. The sides take turns."""
    runs = {side: [[] for _ in range(ORDERS)] for side in sides}
    for _ in range(RUNS):
        for number in range(1, ORDERS + 1):
            for side in sides:
                command = [order(side, number), *options, source, "-o", output]
                runs[side][number - 1].append(user_time(command))
    return [runs[side] for side in sides]


def times(old, new, sources):
    if old == new:
        sys.exit("layouts.py: these are the same builds")
    for side in [old, new]:
        check_moved(side)
    with tempfile.TemporaryDirectory() as directory:
        output = os.path.join(directory, "program")
        # The first run of a compiler makes its images of the library, which are others with -O.
        for side in [old, new]:
            for number in range(1, ORDERS + 1):
                for options in MODES:
                    user_time([order(side, number), "--edition", "2021", *options, sources[0], "-o", output])
        for source in sources:
            for options in MODES:
                a, b = measure([old, new], ["--edition", "2021", *options], source, output)
                name = f"{os.path.basename(source)} {' '.join(options)}"
                print(f"{name:24}{stats.value(a):9.2f} -> {stats.value(b):9.2f} ms  {stats.compare(b, a)}", flush=True)


# ---- the alarm ----

def phase_times(command):
    """The phases of --time in ms, with the steps that SUBT=1 adds."""
    text = subprocess.run([*command, "--time"], check=True, capture_output=True, text=True, env={**os.environ, "SUBT": "1"}).stderr
    found = {}
    for name, value in re.findall(r"([a-z]\w*) (\d+\.\d+)", text.split(" ms |")[0]):
        found[name] = found.get(name, 0) + float(value)
    return found


def phases(out, source):
    """Says which phases differ by more than ALARM between orders, and by more than a hundredth of the whole. The least of RUNS_OF_PHASES counts: what disturbs a run only adds to it."""
    check_moved(out)
    with tempfile.TemporaryDirectory() as directory:
        for threads in ["1", "8"]:
            least = {}
            for _ in range(RUNS_OF_PHASES):
                for number in range(1, ORDERS + 1):
                    command = [order(out, number), "--edition", "2021", "-C", "debug-assertions=on", "-j", threads, source, "-o", os.path.join(directory, "program")]
                    time.sleep(PAUSE)
                    for name, value in phase_times(command).items():
                        orders = least.setdefault(name, {})
                        orders[number] = min(value, orders.get(number, value))
            total = min(least["total"].values())
            print(f"-j {threads}, ms in the best and the worst order:")
            for name, orders in least.items():
                best, worst = min(orders.values()), max(orders.values())
                if worst < total / 100:
                    continue
                spread = 100 * (worst / best - 1)
                print(f"  {name:10}{best:9.2f}{worst:9.2f}  {spread:5.1f} %{'   <-- depends on the order' if spread > ALARM and worst - best > total / 100 else ''}")


def main():
    arguments = sys.argv[1:]
    if len(arguments) == 3 and arguments[0] == "build":
        build(*arguments[1:])
    elif len(arguments) >= 4 and arguments[0] == "times":
        times(arguments[1], arguments[2], arguments[3:])
    elif len(arguments) == 3 and arguments[0] == "phases":
        phases(*arguments[1:])
    elif WRAPPER_OUTPUT in os.environ:
        sys.exit(link(arguments, os.environ[WRAPPER_OUTPUT]))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
