#!/usr/bin/python3
"""dev CMD: a lane of its own beside the line of tools/turn.py, on leaf as ~/src/derust/dev, for whoever tries a guess: an incremental build in an own folder, then the new compiler on a small program.

    TURN_NAME="borrow checker" ~/src/derust/dev cargo build --profile iter --offline

It starts at once, whatever stands in line. For that it is small: one job for each name at a time (the next one waits for it), 4 cores, 12 GB of memory, 20 minutes, and behind the jobs of the line where cores are short.
What takes a machine goes into the line: quick.py, checks, rounds over programs, fuzzers are refused.
Only a benchmark holds it back: none starts while the machine drains for one, and those that run are frozen while it runs. That time does not count."""

import fcntl
import glob
import json
import os
import re
import signal
import subprocess
import sys
import time

DIR = os.environ.get("DERUST_LOCKS", os.path.expanduser("~/src/derust/target"))
CORES, MEMORY, SECONDS = 4, "12G", int(os.environ.get("DEV_SECONDS", "1200"))
DRAIN = int(os.environ.get("QUIET_DRAINS", "1200"))  # as in tools/turn.py
REFUSED = re.compile(r"\b(quick|check|batch|landing|apps|borrows|cratetests|realcrates|realtrees|upstream|crowd|creep|creeprun|selfhost|slowcrates|all_errors)\.(py|sh)\b|\w*fuzz\w*\.py\b|\btests/ui\b|\bcheck-all\b")
SCOPES = f"/sys/fs/cgroup/user.slice/user-{os.getuid()}.slice/user@{os.getuid()}.service/app.slice"


def lock(path, how):
    """The open file if it can be locked now, or None."""
    f = open(path, "a")
    try:
        fcntl.flock(f, how | fcntl.LOCK_NB)
        return f
    except BlockingIOError:
        f.close()


def read(path):
    try:
        with open(path) as f:
            return f.read()
    except OSError:
        return ""


def benchmark():
    """Does one run now, or does the next of a round begin in a moment? It has the machine alone."""
    machine = lock(f"{DIR}/machine.lock", fcntl.LOCK_SH)
    if not machine:
        return True
    machine.close()
    ended = (read(f"{DIR}/timings.last").split() + ["0", "0"])[1]
    return bool(waiting()) and time.time() - int(ended) < 3


def waiting():
    """Since when each benchmark waits that may stop others: not those that could go to the other machine."""
    try:
        away = time.time() - os.path.getmtime(f"{DIR}/elsewhere") < 100
    except OSError:
        away = False
    found = []
    if os.path.exists(f"{DIR}/no-drain"):
        return found
    for path in glob.glob(f"{DIR}/timings/*"):
        name = os.path.basename(path)
        if os.path.exists(f"/proc/{name.rpartition('.')[2]}") and (not away or "given" in read(path)):
            found.append(int(name.split(".")[0].lstrip("z0") or 0) / 1e9)
    return found


def drains():
    return any(time.time() - at >= DRAIN for at in waiting())


def refuse(why):
    sys.exit(f"dev: {why}. In the line: ~/src/derust/busy CMD")


class Job:
    def __init__(self, name, command):
        self.unit = f"dev-{os.getpid()}-{time.time_ns()}.scope"
        self.note, self.frozen = dict(name=name, command=" ".join(command)[:2000], folder=os.getcwd(), pid=os.getpid(), start=time.time(), paused=0), False
        limits = [f"MemoryMax={MEMORY}", "MemorySwapMax=0", f"CPUQuota={100 * CORES}%", "CPUWeight=30", "OOMPolicy=continue"]
        environment = {**os.environ, "CORES": str(CORES), "CARGO_BUILD_JOBS": str(CORES), "MACHINE": os.uname().nodename, "TURN_HELD": f"dev {os.getpid()}"}
        environment.setdefault("DERUST_CACHE", os.path.expanduser("~/src/derust/target/std"))
        self.process = subprocess.Popen(["systemd-run", "--user", "--scope", "-q", "--collect", f"--unit={self.unit}", *(x for limit in limits for x in ("-p", limit)), "nice", "-n", "5", *command], env=environment)

    def freeze(self, wanted):
        """Stops all its processes where they are, or lets them go on."""
        try:
            with open(f"{SCOPES}/{self.unit}/cgroup.freeze", "r+") as f:
                f.write(str(int(wanted)))
        except OSError:
            return  # it has ended, or has not quite begun
        self.frozen = wanted

    def tell(self, sig):
        self.freeze(False)
        for pid in read(f"{SCOPES}/{self.unit}/cgroup.procs").split():
            try:
                os.kill(int(pid), sig)
            except ProcessLookupError:
                pass

    def end(self, sig):
        """Tells all that it has started, and after some seconds by KILL."""
        self.tell(sig)
        until = time.time() + 5
        while time.time() < until and read(f"{SCOPES}/{self.unit}/cgroup.procs").split():
            time.sleep(0.1)
            self.process.poll()
        self.tell(signal.SIGKILL)

    def attend(self, path):
        """Until it has ended: its exit code."""
        looked = time.time()
        while True:
            try:
                return self.process.wait(0.3)
            except subprocess.TimeoutExpired:
                pass
            now, wanted = time.time(), benchmark()
            if self.frozen:
                self.note["paused"] += now - looked
            looked = now
            if wanted != self.frozen:
                self.freeze(wanted)
            write(path, {**self.note, "frozen": self.frozen})
            if now - self.note["start"] - self.note["paused"] > SECONDS:
                print(f"dev: ended after {SECONDS // 60} minutes; what takes longer goes into the line: ~/src/derust/busy CMD", file=sys.stderr)
                self.end(signal.SIGTERM)
                self.process.wait()
                return 124


def write(path, note):
    with open(f"{path}.new", "w") as f:
        json.dump(note, f)
    os.replace(f"{path}.new", path)


def main():
    command, name = sys.argv[1:], os.environ.get("TURN_NAME", "")
    if not command:
        sys.exit(__doc__)
    held, _, pid = os.environ.get("TURN_HELD", "").partition(" ")
    if held and os.path.exists(f"/proc/{pid or 'none'}"):  # within a job: it has its place
        os.execvp(command[0], command)
    if not name:
        refuse('it needs a name, for one job each: TURN_NAME="who" ~/src/derust/dev CMD')
    if found := REFUSED.search(" ".join(command)):
        refuse(f"{found[0]} takes a machine")
    os.makedirs(f"{DIR}/lane", exist_ok=True)
    path = f"{DIR}/lane/{re.sub(r'[^A-Za-z0-9]+', '-', name)}"
    asked = time.time()
    while not (mine := lock(f"{path}.lock", fcntl.LOCK_EX)):
        time.sleep(0.2)
    while benchmark() or drains():
        write(f"{path}.json", dict(name=name, command=" ".join(command)[:2000], folder=os.getcwd(), pid=os.getpid(), start=0, asked=asked))
        time.sleep(0.5)
    job = Job(name, command)
    told = []

    def pass_on(sig, _):
        told.append(sig)
        job.end(sig)

    for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(sig, pass_on)
    code = 126
    try:
        code = job.attend(f"{path}.json")
    finally:
        with open(f"{DIR}/dev.log", "a") as f:
            f.write("\t".join(map(str, (round(asked), round(job.note["start"]), round(time.time()), 128 + told[0] if told else code, round(job.note["paused"]), name, job.note["command"].replace("\n", " ").replace("\t", " ")))) + "\n")
        if os.path.exists(f"{path}.json"):
            os.remove(f"{path}.json")
    sys.exit(128 + told[0] if told else 128 - code if code < 0 else code)


if __name__ == "__main__":
    main()
