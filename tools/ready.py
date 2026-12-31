#!/usr/bin/env python3
"""May this compiler go onto main? What tools/ready.sh runs on the machine for tests:

    tools/ready.py COMPILER [--update]

Our own programs (tests/lowering.py) beside the projects and crates of tests/ready.txt, all with the borrow checker on;
and tests/borrowck.py: valid programs that it must accept, wrong ones that it must not.
Each line of tests/ready.txt says what passes on main: `project NAME TARGETS TESTS` by tools/apps.py, and `crate NAME`
by tools/cratetests.py, whose own list has the number.
Less than that is a no. What passes though the lists say that it does not is told and does no harm. --update writes the list anew."""
import fcntl
import json
import os
import re
import subprocess
import sys
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = f"{ROOT}/tests/ready.txt"
# A folder of its own, beside that of the scoreboard: tools/apps.py lets one run at a time into it. It fills itself when it is gone.
APPS = "/scratch/derust/ready"


def lines():
    with open(LIST) as f:
        return [line.split() for line in f if line.strip() and not line.startswith("#")]


class Step(threading.Thread):
    """One tool, beside the others; `look` turns what it printed into what is wrong."""

    def __init__(self, name, command, look, **environment):
        super().__init__()
        self.name, self.command, self.look = name, command, look
        self.environment = {**os.environ, "DERUST_BORROWCK": "yes", "CARGO_JOBS": "2", **environment}
        self.wrong = [f"{name}: did not end"]

    def run(self):
        started = time.time()
        done = subprocess.run(self.command, cwd=ROOT, env=self.environment, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
        try:
            self.wrong = self.look(done.stdout, done.returncode)
        except Exception as fault:  # what cannot be read is no yes
            self.wrong = [f"{self.name}: {fault!r}: {done.stdout[-1500:]}"]
        print(f"{self.name}: {time.time() - started:.0f} s, {len(self.wrong)} wrong", flush=True)


def own(said, _):
    if not re.search(r"^lowering: \d+ bodies of \d+ programs taken", said, re.M):
        return [f"our programs: {said[-1500:]}"]
    for line in re.findall(r"^gone, .*", said, re.M):
        print(f"  {line} (tests/lowering.txt)")
    return [f"our programs: {line}" for line in re.findall(r"^(?:new: |fewer ).*", said, re.M)]


def main():
    compiler, update = os.path.abspath(sys.argv[1]), "--update" in sys.argv
    listed = lines()
    projects = {name: (int(targets), int(tests)) for kind, name, targets, tests in (x for x in listed if x[0] == "project")}
    crates = [x[1] for x in listed if x[0] == "crate"]
    now = {}

    def of_projects(said, _):
        wrong = []
        for name, (targets, tests) in projects.items():
            results = [json.load(open(x)) for x in os.scandir(f"{APPS}/results") if re.match(rf"{re.escape(name)}-\d[^-]*\.json$", x.name) and x.stat().st_mtime > started]
            if len(results) != 1 or "good" not in results[0]:
                wrong.append(f"{name}: not compared: {said[-800:]}")
                continue
            result = results[0]
            built = result["targets"] - len(result["missing"])
            # One that fails only now and then says nothing.
            good = result["good"] + len(result.get("unsteady", []))
            now[name] = f"{built} {good}"
            # On another machine rustc's own may pass one test fewer: ripgrep's 128 on simbox are 127 on leaf.
            tests = min(tests, result["tests"])
            if built < targets or good < tests or result["runs"] or result.get("bad ends"):
                errors = "\n".join(f"    {target}: {error[:500]}" for target, error in list(result.get("errors", {}).items())[:3])
                failures = json.dumps([result.get("failures"), result["runs"], result.get("bad ends")])[:600]
                wrong.append(f"{name}: builds {built} of {targets} targets, {good} of {tests} tests pass\n{errors or '    ' + failures}")
        return wrong

    def of_crates(said, _):
        wrong = [f"crate {line}" for line in re.findall(r"^WORSE: (.*)", said, re.M)]
        if not re.search(r"^tests of real crates: ", said, re.M):
            wrong.append(f"crates: {said[-1500:]}")
        return wrong

    def of_borrowck(said, _):
        wrong = [f"borrowck: {line}" for line in re.findall(r"^NEW: (.*)", said, re.M)]
        if not re.search(r"^borrowck: rejects ", said, re.M):
            wrong.append(f"borrowck: {said[-1500:]}")
        return wrong

    os.makedirs(APPS, exist_ok=True)
    with open(f"{APPS}/ready.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)  # another tree's run
        started = time.time()
        steps = [
            Step("our programs", ["python3", "tests/lowering.py", compiler], own, CORES="3"),
            Step("borrow checker", ["python3", "tests/borrowck.py", compiler], of_borrowck, CORES="2"),
            Step("projects", ["python3", "tools/apps.py", "run", compiler, *projects, "--again", "-j", "2"], of_projects, APPS=APPS),
            Step("crates", ["python3", "tools/cratetests.py", compiler, *crates, "-j", "2"], of_crates, CARGO_HOME=os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo"))),
        ]
        for step in steps:
            step.start()
        for step in steps:
            step.join()
    wrong = [line for step in steps for line in step.wrong]
    if update:
        with open(LIST) as f:
            text = f.read()
        text = re.sub(r"^project (\S+) .*", lambda m: f"project {m[1]} {now[m[1]]}" if m[1] in now else m[0], text, flags=re.M)
        os.makedirs("target/ready-list", exist_ok=True)
        with open("target/ready-list/ready.txt", "w") as f:
            f.write(text)
    print(*wrong, sep="\n")
    print(f"NOT READY: {len(wrong)} things that pass on main do not pass here" if wrong else "READY: push it")
    return 0 if update or not wrong else 1


if __name__ == "__main__":
    sys.exit(main())
