#!/usr/bin/python3 -IS
"""tools/turn.py is ~/src/derust/quiet and ~/src/derust/busy on the machine for checks and timings: see tools/host.sh.
busy CMD: each has a ticket in target/queue, TIME.PID, with a 0 in front for `cargo build`, which others wait for; first come first served. Who is first takes a place
  (busy.1 to 3, or as many as target/places says: more than 3 on the machine for tests, as long as 12 GB of memory are free), then its share of the machine, and then leaves the line.
  LATER=1 busy CMD: behind all that is not `later` (fuzzers for long runs). FIRST=1 busy CMD: in front of all others, for what lands on main.
quiet CMD: a timing, alone on the machine; its ticket is in target/timings until it has the machine, and only the first there tries for it. (LATER=1: behind the other timings.)
  It takes the machine when it is free. If not, it holds the others up for a minute, as a longer wait would leave the machine idle; all timings together do so once in two minutes at most.
  When one has waited for 20 minutes, no busy job starts any more, of whatever kind; those that run go on to their end. Then all timings in line run one after the other, also those that come before the last has ended.
  After 45 minutes of that no further one begins and the others get a turn: the timings that are left wait as if they had just come.
Nobody has to clear any of this away: it follows from the tickets of living processes, from locks, and from times (target/timings.last: when the timings in a row began, and when the last one ended, 0 while it runs).
The exit code is that of CMD. TERM, INT and HUP go on to CMD and all that it started. TURN_NAME: whose job it is, for tools/queueview.py. For tests: DERUST_LOCKS, a folder in place of target."""
# Starting it costs about 15 ms: hence no modules that load many others (re, subprocess), and -IS.
import fcntl, os, resource, signal, sys, time

ENV = dict(v.split(b"=", 1) for v in open("/proc/self/environ", "rb").read().split(b"\0") if b"=" in v)  # os.environ may have been changed by Python itself
get = lambda name, default="": os.fsdecode(ENV.get(name.encode(), b"")) or default
DRAIN, WAIT, BACK, ROW = (int(get("QUIET_" + n, d)) for n, d in (("DRAINS", "1200"), ("WAITS", "60"), ("BACK", "120"), ("ROW", "2700")))  # the 20 minutes, the one, the two, the 45; tools/queueview.py has them too
HOME = get("HOME") + "/src/derust"
DIR = get("DERUST_LOCKS", HOME + "/target")
KIND, CMD = os.path.basename(sys.argv[0]), sys.argv[1:]
LINE = DIR + ("/queue" if KIND == "busy" else "/timings")
SIGNALS = [s for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP) if signal.getsignal(s) != signal.SIG_IGN]  # nohup: not those that the caller ignores


def read(path):
    try:
        with open(path, "rb") as f:
            return f.read()
    except OSError:
        return b""


def is_build(args):
    """`cargo build`, also behind `timeout 900`, `nice -n 5`, `env X=Y`, and `cargo +TOOLCHAIN build`."""
    args = [*args, "", "", ""]
    while os.path.basename(args[0]) in ("timeout", "nice", "env"):
        args.pop(0)
        while args[0][:1] == "-" or "=" in args[0] or args[0][:1].isdigit():
            del args[: 2 if args[0] in ("-s", "-k", "-n", "-u", "-C") else 1]
        args += ["", "", ""]
    return os.path.basename(args[0]) == "cargo" and args[2 if args[1][:1] == "+" else 1] == "build"


def living(folder, kinds):
    """The tickets there of processes that live, in order; others are thrown away. A process may have the number of a dead one, so its kind has to fit."""
    found = []
    for ticket in sorted(os.listdir(folder)):
        args = read(f"/proc/{ticket.rpartition('.')[2]}/cmdline").split(b"\0")
        if os.path.basename(args[0]).startswith((b"python3", b"bash")) and any(os.path.basename(a).decode(errors="replace") in kinds for a in args[1:3]):
            found.append(ticket)
        else:
            leave(f"{folder}/{ticket}")
    return found


def leave(ticket):
    try:
        os.unlink(ticket)
    except FileNotFoundError:
        pass


def came(ticket):
    return int(ticket.lstrip("z").partition(".")[0]) // 10**9


def die(sig):
    """Ends by a signal that was held back, as if it had not been."""
    signal.signal(sig, signal.SIG_DFL)
    os.kill(os.getpid(), sig)
    signal.pthread_sigmask(signal.SIG_SETMASK, [])


def pause(seconds):
    """Sleeps while it waits for its turn; a signal ends that."""
    got = signal.sigtimedwait(SIGNALS, seconds)
    if got:
        leave(TICKET)
        die(got.si_signo)


def folder():
    """Where it was started, by the name that the caller has for it. Asked once: CMD may remove it."""
    try:
        return get("PWD") if get("PWD") and os.path.realpath(get("PWD")) == os.getcwd() else os.getcwd()
    except FileNotFoundError:
        return get("PWD", "?")


def lock(name, how):
    """The lock, open, or None if it is taken. CMD does not get it."""
    f = os.open(f"{DIR}/{name}", os.O_RDWR | os.O_CREAT, 0o664)
    try:
        fcntl.flock(f, how | fcntl.LOCK_NB)
        return f
    except BlockingIOError:
        os.close(f)


def first():
    """Is it first in its line? A ticket that was thrown away by mistake comes back."""
    if not os.path.exists(TICKET):
        open(TICKET, "w").close()
    return living(LINE, ("busy", "quiet"))[:1] == [os.path.basename(TICKET)]


def note(began, ended):
    """Writes timings.last, as a whole: others read it at any time."""
    with open(f"{DIR}/timings.last.{os.getpid()}", "w") as f:
        f.write(f"{began} {ended}\n")
    os.replace(f.name, DIR + "/timings.last")


def last(mend=False):
    """What timings.last says. mend, for who has the machine: if the last timing did not tell its end, it was killed with -9."""
    began, ended = (int(n) for n in read(DIR + "/timings.last").split() or (0, 0))
    if mend and began and not ended:
        ended = int(time.time())
        note(began, ended)
    return began, ended


def in_row(at, began, ended):
    """Is a timing that came at that time one of those in a row?"""
    return began and time.time() - began < ROW and (not ended or at <= ended)


def drains():
    """May no busy job start, because a timing has waited for long enough or is one of those in a row?"""
    began, ended = last()
    tickets = [came(t) for t in living(DIR + "/timings", ("quiet",))]
    return any(in_row(at, began, ended) or time.time() - max(at, ended) >= DRAIN for at in tickets)


def rest():
    """Have the timings in a row had their time, just now?"""
    began, ended = last()
    return began and time.time() - began >= ROW and time.time() - ended < BACK


def place():
    places = int(read(DIR + "/places") or 3)
    if places > 3 and int(read("/proc/meminfo").partition(b"MemAvailable:")[2].split()[0]) >> 20 < 12:
        return None
    return next((f for f in (lock(f"busy.{i + 1}", fcntl.LOCK_EX) for i in range(places)) if f is not None), None)


# Everything is decided by the one who has gate.lock.
def start_busy(held):
    """One try: may it start now? What it locks is put into held."""
    if not first() or drains():
        return False
    for take in (place, lambda: lock("gate.lock", fcntl.LOCK_EX), lambda: lock("machine.lock", fcntl.LOCK_SH)):
        held.append(take())
        if held[-1] is None:
            return False
    last(mend=True)
    return not drains()


def start_quiet(held):
    held.append(lock("gate.lock", fcntl.LOCK_EX) if first() else None)
    if held[0] is None:
        return False
    machine = lock("machine.lock", fcntl.LOCK_EX)
    if machine is None:
        until = None
        if not drains():
            if time.time() - int(read(DIR + "/timings.try") or 0) < BACK or rest():
                return False
            until = time.time() + WAIT
        while machine is None and (until is None or time.time() < until):
            pause(0.1)
            machine = lock("machine.lock", fcntl.LOCK_EX)
        if until:
            with open(DIR + "/timings.try", "w") as f:
                f.write(str(int(time.time())))
    held.append(machine)
    if machine is None:
        return False
    # It has the machine, and gives it back if the timings in a row have had their time and others wait.
    began, ended = last(mend=True)
    if not drains() and rest() and living(DIR + "/queue", ("busy", "quiet")):
        return False
    note(began if in_row(came(os.path.basename(TICKET)), began, ended) else int(time.time()), 0)
    return True


def log(code=""):
    """A line in target/queue.log when CMD starts, and the same with the time and the exit code when it ends (`killed` if this program was told to end; no second line after kill -9)."""
    parts = [os.path.basename(TICKET), KIND, START, int(time.time()) if code != "" else "", code, get("TURN_NAME"), FOLDER, " ".join(CMD)[:2000]]
    try:
        with open(DIR + "/queue.log", "ab", 0) as f:
            f.write(os.fsencode("\t".join(" ".join(str(p).replace("\t", " ").split("\n")) for p in parts) + "\n"))
    except OSError:
        pass


def cut_log():
    """A timing is alone on the machine, so nobody else can write to the log while it is cut."""
    lines = read(DIR + "/queue.log").splitlines(True)
    if len(lines) > 1000:
        with open(DIR + "/queue.log.new", "wb") as f:
            f.writelines(lines[-1000:])
        os.replace(f.name, DIR + "/queue.log")


def run():
    """Starts CMD, with the signals as this program got them. Its process, and the name that systemd gave to it and all that it starts."""
    unit, command = f"busy-{os.getpid()}-{time.time_ns()}", CMD
    if KIND == "busy":
        # A program that runs away must not take the whole machine with it (leaf, 2026-12-25): 40 % of the memory, all its processes together, and no swap.
        # It has a name of its own: the usual one is made from the process id, which CMD keeps, so a `systemd-run` in CMD would fail.
        # Not `ulimit -v`: the compiler reserves 32 GB of addresses that it never uses. TURN_WEIGHT: its share of the processors when there are too few, 100 for others.
        limits = ["MemoryMax=" + get("TURN_MEMORY", "40%"), "MemorySwapMax=0", "CPUWeight=" + get("TURN_WEIGHT", "100"), "OOMPolicy=continue"]
        command = ["systemd-run", "--user", "--scope", "-q", "--collect", "--unit=" + unit, *(a for limit in limits for a in ("-p", limit)), *CMD]
    ENV.setdefault(b"DERUST_CACHE", os.fsencode(HOME + "/target/std"))
    child = os.fork()
    if child:
        return child, unit
    try:
        # No dumps of programs that crash. Where the system gives dumps to a program (systemd-coredump), a limit of 0 does not prevent them, one of a single byte does;
        # the filter makes them nearly empty where a script below sets 0 again.
        try:
            resource.setrlimit(resource.RLIMIT_CORE, (1, 1))
            with open("/proc/self/coredump_filter", "w") as f:
                f.write("0")
        except (OSError, ValueError):
            pass
        restore()
        try:
            os.execvpe(command[0], command, ENV)
        except OSError as error:
            if error.errno == 8:  # a script without #!
                os.execve("/bin/sh", ["sh", *command], ENV)
            os.write(2, os.fsencode(f"{KIND}: {command[0]}: {error.strerror}\n"))
            os._exit(127 if error.errno == 2 else 126)
    finally:
        os._exit(126)


def restore():
    """In a child: signals work again as usual."""
    for s in (signal.SIGPIPE, signal.SIGXFSZ, *([signal.SIGINT] if signal.SIGINT in SIGNALS else [])):
        signal.signal(s, signal.SIG_DFL)
    signal.pthread_sigmask(signal.SIG_SETMASK, [])


def watcher():
    """A signal for the whole group (Ctrl-C, `timeout`) has reached most of CMD already, and a second one would disturb it while it tidies up. This process in the same group tells: it has ended then.
    It has no locks and nothing open but a pipe, which ends when this program does."""
    end, keep = os.pipe()
    child = os.fork()
    if not child:
        try:
            os.dup2(end, 0)
            os.closerange(1, 256)
            restore()
            os.read(0, 1)
        finally:
            os._exit(0)
    os.close(end)
    return child, keep


def family(child, unit, known=()):
    """The processes of CMD that live, by their parents and by the unit. One of a timing that has left its parent before is not found."""
    group = read(f"/proc/{child}/cgroup").decode().strip().partition("::")[2]
    if group.endswith(f"/{unit}.scope"):
        family.scope = group
    found, look = set(), [child, *known, *(int(p) for p in read(f"/sys/fs/cgroup{family.scope}/cgroup.procs").split())]
    while look:
        p = look.pop()
        if p not in found and stat(p)[0] not in ("", "Z"):
            found.add(p)
            for thread in os.listdir(f"/proc/{p}/task") if os.path.isdir(f"/proc/{p}/task") else ():
                look += map(int, read(f"/proc/{p}/task/{thread}/children").split())
    return found


family.scope = "/none"


def stat(pid):
    """Its state (empty if there is none), and its process group."""
    part = read(f"/proc/{pid}/stat").rpartition(b")")[2].decode().split()
    return (part[0], int(part[2])) if part else ("", 0)


def tell(sig, pids, group=None):
    """Not to those in the group that had it already, nor to one behind a `timeout` in CMD: that has a group of its own and passes it on."""
    for p in pids:
        own = stat(p)[1]
        if own and own != group and not (own != p and own in pids and read(f"/proc/{own}/comm") == b"timeout\n"):
            try:
                os.kill(p, sig)
            except ProcessLookupError:
                pass


def attend(child, unit):
    """Waits until CMD has ended, and passes signals on: its status, and the last signal. The locks stay taken until all that it started has ended too, or a timing would begin beside it."""
    watch, got, pids = watcher(), None, set()
    while True:
        sig = signal.sigwaitinfo([*SIGNALS, signal.SIGCHLD]).si_signo
        if sig != signal.SIGCHLD:
            got, pids = sig, family(child, unit, pids)
            time.sleep(0.3)
            whole = os.waitpid(watch[0], os.WNOHANG)[0]
            tell(sig, pids, os.getpgrp() if whole else None)
            if whole:
                os.close(watch[1])
                watch = watcher()
        # Also after a signal: several SIGCHLD may have come as one.
        pid, status = os.waitpid(child, os.WNOHANG)
        if pid:
            break
    # What CMD has left behind has two seconds, then it is told by TERM: it may ignore INT and HUP.
    told, since = set(), time.time()
    while got and (pids := family(child, unit, pids)):
        more = signal.sigtimedwait(SIGNALS, 0.1)
        if more:
            tell(more.si_signo, pids)
        if time.time() - since > 2:
            tell(signal.SIGTERM, pids - told)
            told |= pids
    return status, got


if not CMD:
    sys.exit(f"{KIND} CMD..: runs CMD when it is its turn, see tools/turn.py")
signal.pthread_sigmask(signal.SIG_BLOCK, [*SIGNALS, signal.SIGCHLD])
signal.signal(signal.SIGCHLD, signal.SIG_DFL)
os.makedirs(DIR + "/timings", exist_ok=True)
FOLDER = folder()
TICKET = LINE + "/" + ("z" if get("LATER") else "") + (("00" if get("FIRST") else "") + ("0" if is_build(CMD) else "") if KIND == "busy" else "") + f"{time.time_ns()}.{os.getpid()}"
open(TICKET, "w").close()
while not (start_busy if KIND == "busy" else start_quiet)(held := []):
    for f in held:
        if f is not None:
            os.close(f)
    pause(0.5)
START = int(time.time())
leave(TICKET)
os.close(held[1 if KIND == "busy" else 0])  # the gate; its place and the machine stay taken until this program ends
if KIND == "quiet":
    cut_log()
log()
status, got = attend(*run())
number = status & 127
# After a signal it ends by that, as if it had not caught it; after INT only if CMD did.
killed = got and (got != signal.SIGINT or number == got or status >> 8 == 130)
if KIND == "quiet":
    try:
        note(last()[0], int(time.time()))
    except OSError:  # a full disk must not change the exit code; then it is as after kill -9
        pass
log("killed" if killed else 128 + number if number else status >> 8)
if killed:
    die(got)
if number not in (0, signal.SIGINT, signal.SIGPIPE):
    print(f"{KIND}: ended by signal {number}: {' '.join(CMD)[:200]}", file=sys.stderr)
sys.exit(128 + number if number else status >> 8)
