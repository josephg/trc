#!/usr/bin/env python3
"""memguard.py [-g GB] CMD.. : runs CMD, a test or a fuzzer, and ends with its exit code. Meanwhile it kills those of its processes, however deep, that use more
than GB (3) of memory, or that have lost their parent for 30 s; when CMD has ended, all that it left. It touches nothing that CMD has not started.
What CMD leaves running on purpose may stay, as long as it keeps to the memory: a process group of its own within the session, as `derust build` and `q` make.
Why: on 2026-12-22 an endless loop in several copies of a test build filled 88 GB of swap and the Mac had to be restarted."""
import argparse, ctypes, os, signal, struct, subprocess, sys, time

ORPHAN = 30  # seconds
libc = ctypes.CDLL(None)


def used(pid, rss):
    """In KB, with what macOS has compressed or swapped out: `ps` leaves that out, and it is most of it once memory is short."""
    if sys.platform != "darwin":
        return rss
    b = ctypes.create_string_buffer(512)
    return struct.unpack_from("<Q", b, 72)[0] >> 10 if libc.proc_pid_rusage(pid, 0, b) == 0 else rss  # ri_phys_footprint


class Guard:
    def __init__(self, command, gb):
        self.most = gb * 1048576
        self.command = subprocess.Popen(command, start_new_session=True)
        self.sessions = {self.command.pid}  # those that CMD or its processes have begun
        self.orphans = {}  # {pid: when it was first seen without a parent}

    def own(self):
        """The processes of CMD: (pid, parent, process group, session, KB, name). One that begins a session is known by its parent, and later by the session."""
        listed = subprocess.run(["ps", "-axo", "pid=,ppid=,pgid=,rss=,stat=,comm="], capture_output=True, text=True, errors="replace", check=True).stdout
        found = {}
        for line in listed.splitlines():
            pid, parent, group, rss, state, name = line.split(None, 5)
            if state.startswith("Z"):
                continue
            try:
                found[int(pid)] = (int(pid), int(parent), int(group), os.getsid(int(pid)), int(rss), name)
            except (ProcessLookupError, PermissionError):
                pass  # it has ended, or belongs to somebody else
        while more := {p[3] for p in found.values() if p[3] not in self.sessions and p[1] in found and found[p[1]][3] in self.sessions}:
            self.sessions |= more
        return [p for p in found.values() if p[3] in self.sessions]

    def look(self, ended=False):
        """Kills what has to go. How many those were."""
        own, now, killed = self.own(), time.monotonic(), 0
        parents = {os.getpid(), *(p[0] for p in own)}
        self.orphans = {p[0]: self.orphans.get(p[0], now) for p in own if p[1] not in parents}
        for pid, _, group, session, rss, name in own:
            memory = used(pid, rss)
            if memory > self.most:
                why = "memory"
            elif group == session and (ended or now - self.orphans.get(pid, now) > ORPHAN):
                why = "left behind" if ended else "orphan"
            else:
                continue
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                continue
            killed += 1
            print(time.strftime("%H:%M:%S"), "killed", pid, why, f"{memory >> 10} MB", name, file=sys.stderr, flush=True)
        return killed


def stop(number, _):
    sys.exit(128 + number)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-g", type=float, default=3, metavar="GB")
    parser.add_argument("command", nargs=argparse.REMAINDER, metavar="CMD")
    args = parser.parse_args()
    if not args.command:
        parser.error("no CMD: it guards only what it runs itself")
    for number in signal.SIGINT, signal.SIGTERM, signal.SIGHUP:
        signal.signal(number, stop)
    guard = Guard(args.command, args.g)
    try:
        while True:
            guard.look()
            try:
                code = guard.command.wait(0.5)
                break
            except subprocess.TimeoutExpired:
                pass
    finally:
        # One that is killed may have begun another since.
        while guard.look(ended=True):
            pass
    sys.exit(code if code >= 0 else 128 - code)


if __name__ == "__main__":
    main()
