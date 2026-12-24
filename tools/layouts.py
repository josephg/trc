#!/usr/bin/env python3
"""Compares two builds of the compiler over several orders of its own fns.

    tools/layouts.py build SRC OUT          PGO build of the tree SRC into OUT, linked in ORDERS random orders: OUT/order.1 ..
    tools/layouts.py times OLD NEW FILE..   compile times of FILEs with both, OLD and NEW being such OUTs

Where a fn happens to lie changes compile time by 1 to 2 %, so one binary per side cannot show a difference as small as that.
There is one training and one compilation per side; only the last step, linking, is done once per order, with the same objects.
Linux only: it uses `--shuffle-sections` of the linker that rustc brings.

`times` prints the difference of the means over the orders with its 95 % interval. An interval with 0 in it is "unresolved".
"""
import os
import re
import resource
import statistics
import subprocess
import sys
import tempfile

ORDERS = 8
RUNS = 2
MODES = [["-j", "1"], ["-j", "1", "-O"]]
# Of Student's distribution, two-sided 95 %, by degrees of freedom.
STUDENT = {7: 2.36, 8: 2.31, 9: 2.26, 10: 2.23, 11: 2.20, 12: 2.18, 13: 2.16, 14: 2.14}
HERE = os.path.dirname(os.path.abspath(__file__))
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
    print(f"{ORDERS} orders in {out}")


def order(out, number):
    return os.path.join(out, f"order.{number}")


def link(arguments, out):
    """Links as asked, and the compiler of the last stage once more in each order."""
    code = subprocess.run(["cc", *arguments]).returncode
    result = arguments[arguments.index("-o") + 1] if "-o" in arguments else ""
    if code or not re.search(r"/use/release/deps/derust-[0-9a-f]+$", result):
        return code
    for number in range(1, ORDERS + 1):
        shuffled = list(arguments)
        shuffled[shuffled.index("-o") + 1] = order(out, number)
        shuffled.append(f"-Wl,--shuffle-sections=.text*={number}")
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
    """Per side and order the median of its runs. The sides take turns."""
    times = {(side, n): [] for side in sides for n in range(1, ORDERS + 1)}
    for _ in range(RUNS):
        for number in range(1, ORDERS + 1):
            for side in sides:
                command = [order(side, number), *options, source, "-o", output]
                times[side, number].append(user_time(command))
    return [[statistics.median(times[side, n]) for n in range(1, ORDERS + 1)] for side in sides]


def difference(old, new):
    """The difference of the means and half of its 95 % interval, both in percent of the old mean (Welch)."""
    a, b = statistics.variance(old) / len(old), statistics.variance(new) / len(new)
    freedom = (a + b) ** 2 / (a ** 2 / (len(old) - 1) + b ** 2 / (len(new) - 1))
    half = STUDENT[max(7, min(14, int(freedom)))] * (a + b) ** 0.5
    mean = statistics.mean(old)
    return 100 * (statistics.mean(new) - mean) / mean, 100 * half / mean


def times(old, new, sources):
    if old == new:
        sys.exit("layouts.py: these are the same builds")
    with tempfile.TemporaryDirectory() as directory:
        output = os.path.join(directory, "program")
        for source in sources:
            for options in MODES:
                a, b = measure([old, new], ["--edition", "2021", *options], source, output)
                change, half = difference(a, b)
                verdict = "unresolved" if abs(change) <= half else "slower" if change > 0 else "faster"
                name = f"{os.path.basename(source)} {' '.join(options)}"
                print(f"{name:24}{statistics.mean(a):9.2f} -> {statistics.mean(b):9.2f} ms  {change:+5.1f} % +- {half:.1f}  {verdict}", flush=True)


def main():
    arguments = sys.argv[1:]
    if len(arguments) == 3 and arguments[0] == "build":
        build(*arguments[1:])
    elif len(arguments) >= 4 and arguments[0] == "times":
        times(arguments[1], arguments[2], arguments[3:])
    elif WRAPPER_OUTPUT in os.environ:
        sys.exit(link(arguments, os.environ[WRAPPER_OUTPUT]))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
