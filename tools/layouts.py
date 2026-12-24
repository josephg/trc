#!/usr/bin/env python3
"""Compares two builds of the compiler over several orders of its own fns.

    tools/layouts.py build SRC OUT          PGO build of the tree SRC into OUT, linked in ORDERS random orders: OUT/order.1 ..
    tools/layouts.py times OLD NEW FILE..   compile times of FILEs with both, OLD and NEW being such OUTs

Where a fn happens to lie changes compile time by 1 to 2 %, so one binary per side cannot show a difference as small as that.
There is one training and one compilation per side; only the last step, linking, is done once per order, with the same objects.
Linux only: it uses `--shuffle-sections` of the linker that rustc brings. That alone moves only cold fns: hot ones are sorted by the
call graph of the PGO profile, which has to be turned off. `times` refuses builds whose fns did not move.

`times` prints the difference with its 95 % interval (tools/stats.py).
"""
import os
import re
import resource
import subprocess
import sys
import tempfile

import stats

ORDERS = 8
RUNS = 2
MODES = [["-j", "1"], ["-j", "1", "-O"]]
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
        # The first run of a compiler makes its images of the library.
        for side in [old, new]:
            for number in range(1, ORDERS + 1):
                user_time([order(side, number), "--edition", "2021", sources[0], "-o", output])
        for source in sources:
            for options in MODES:
                a, b = measure([old, new], ["--edition", "2021", *options], source, output)
                name = f"{os.path.basename(source)} {' '.join(options)}"
                print(f"{name:24}{stats.value(a):9.2f} -> {stats.value(b):9.2f} ms  {stats.compare(b, a)}", flush=True)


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
