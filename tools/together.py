"""Commands that run at the same time, where the first that fails ends the others: used by tools/landing.py and tools/check.py.

    tools/together.py --stop PID FOLDER    stops that process and all its children, if it works in FOLDER (Linux)
"""
import os
import signal
import subprocess
import sys
import time

SECONDS_TO_END = 20


class Command:
    """`file`: where its output goes."""

    def __init__(self, name, words, file, cwd=None, environment=None):
        self.name, self.words, self.file, self.cwd, self.environment = name, words, file, cwd, environment
        self.process = None
        self.seconds = 0.0

    def start(self):
        self.started = time.time()
        with open(self.file, "w") as out:
            self.process = subprocess.Popen(self.words, cwd=self.cwd, env=self.environment, stdin=subprocess.DEVNULL,
                                            stdout=out, stderr=subprocess.STDOUT)

    def output(self):
        with open(self.file, errors="replace") as f:
            return f.read()


def ended_well(command):
    return command.process.returncode == 0


def run(commands, passed=ended_well, on_end=lambda command, good: None):
    """Runs them all. Returns the first that did not pass, whose fellows are stopped with their children, or None."""
    for command in commands:
        command.start()
    waiting = list(commands)
    try:
        while waiting:
            for command in [c for c in waiting if c.process.poll() is not None]:
                waiting.remove(command)
                command.seconds = time.time() - command.started
                good = passed(command)
                on_end(command, good)
                if not good:
                    return command
            time.sleep(0.2)
        return None
    finally:
        for command in waiting:
            stop(command.process.pid)
            command.process.wait()


# ---- stopping ----

def children():
    """{process: its children}"""
    found = {}
    for line in subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout.splitlines():
        pid, parent = map(int, line.split())
        found.setdefault(parent, []).append(pid)
    return found


def descendants(pid):
    family = children()
    found = []
    todo = [pid]
    while todo:
        for child in family.get(todo.pop(), []):
            found.append(child)
            todo.append(child)
    return found


def send(pids, what):
    for pid in pids:
        try:
            os.kill(pid, what)
        except (ProcessLookupError, PermissionError):
            pass


def is_alive(pid):
    state = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return bool(state) and not state.startswith("Z")


def stop(pid):
    """Stops a process that we started and all that it has started. It gets SIGTERM and may tidy up; its children are killed."""
    held = set()
    # What is held starts no more children.
    while new := [p for p in descendants(pid) if p not in held]:
        send(new, signal.SIGSTOP)
        held.update(new)
    send([pid], signal.SIGTERM)
    send(held, signal.SIGKILL)
    end = time.time() + SECONDS_TO_END
    while is_alive(pid) and time.time() < end:
        time.sleep(0.1)
    # What it may have started in the meantime.
    send([*descendants(pid), pid], signal.SIGKILL)


def main():
    if len(sys.argv) != 4 or sys.argv[1] != "--stop":
        sys.exit(__doc__)
    pid, folder = int(sys.argv[2]), os.path.realpath(sys.argv[3])
    # The number may belong to another process by now.
    if os.path.realpath(f"/proc/{pid}/cwd") == folder:
        stop(pid)
        print("stopped")


if __name__ == "__main__":
    main()
