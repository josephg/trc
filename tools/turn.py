#!/usr/bin/python3 -IS
"""tools/turn.py is ~/src/derust/quiet and ~/src/derust/busy on the machine for checks and timings: see tools/host.sh.
busy CMD: each has a ticket in target/queue, TIME.PID, with a 0 in front for `cargo build`, which others wait for; first come first served. Who is first starts when as many cores
  are free as it takes on average (and 12 GB of memory, unless nothing else runs). More are given out as long as there is room in what the cores really do (/proc/stat, not the load, which counts threads that wait for their quota):
  half as many again with up to 26 of 32 at work, or with what the job takes still free; and up to twice as many with up to 20. Jobs seldom use all that they ask for.
  If there are too few for it, others that fit go ahead, but only until it has waited for 5 minutes, and never before a FIRST one.
  After that all hold back for it, as they do for timings (below). If that has gone on for 5 minutes and a job from before it still runs, those that are known to be short
  start meanwhile: 5 minutes at most by their own `timeout`, or as the same command took before. When that job ends, nothing new starts.
  One that will be through before a running job is, by what both took before, starts at any time. And one of more than 5 minutes does not begin shortly before a timing has waited for 20.
  CORES=N busy CMD: so many at most, by a quota. Else by CMD: `-j N` or JOBS=N, 8 for cargo, 16 for quick.py, and 4 for what is not known; never more than 16 (`cores_of`). CMD finds the number in CORES, and the name of the machine in MACHINE.
  Who will be through in 30 seconds, by its last three times or its own `timeout`, starts at once, whatever stands in line, and who will in 100 waits for one minute at most:
  behind most of these somebody waits. For them, and for tools/dev.py, 8 of 32 cores stay free of all others but the FIRST ones. (Not while the machine drains for a timing: then as below.)
  LATER=1 busy CMD: behind all that is not `later` (fuzzers and rounds, which can wait), and only while none of these waits. Every fuzzer (*fuzz*.py) is one, but one of them has a place at any time, with 4 cores.
  CHECK=1 busy timeout 300 CMD: a fuzzer that decides about a hash, five minutes at most: a test like others.
  One round over real programs (TURN_YIELDS=1) has a place at any time, with 6 cores, or 4 on simbox.
  TURN_YIELDS=1 as well: no timing waits for it, it is frozen while one runs. Only for what looks into the file $TURN_PAUSED before it calls something too slow: there it finds for how many
  seconds it has stood still. A `timeout` or a fuzzer with limits of its own would count them.
  FIRST=1 busy CMD: in front of all others, for what lands on main. Of quick.py with it only two run at a time, but for that of tools/landing.py: it says LANDING=1 and is before them.
  Who has waited for 10 minutes stands among the builds, by the time it came: before those that came after it.
  Who has waited for 30 minutes stands among the FIRST ones, so before all of them that came later: with a landing after the other, nobody else had a turn (28 December 2026).
quiet CMD: a timing, alone on the machine; its ticket is in target/timings until it has the machine, and only the first there tries for it. (LATER=1: behind the other timings.)
  It takes the machine when it is free, and holds nobody back for the first 20 minutes.
  When one has waited for 20 minutes, no busy job starts any more, of whatever kind; those that run go on to their end. Then all timings that are in line when the first of them begins run one after the other.
  One that comes later waits for the next round: that begins 20 minutes after the end of this one at the earliest, or when the machine is free by itself.
  After 45 minutes of that no further one begins and the others get a turn: the timings that are left wait as if they had just come.
  None of this as long as another machine takes the benchmarks (target/elsewhere, which tools/queueview.py renews): then a timing here waits until the machine is free by itself.
  ON=NAME: it was given to that machine on purpose, as only times from one can be compared. There it has the whole of the above, elsewhere it is refused.
Nobody has to clear any of this away: it follows from the tickets of living processes, from locks, and from times (target/timings.last: when the timings in a row began, and when the last one ended, 0 while it runs).
busy or quiet within a job of either runs CMD at once, in the place that the job has: it would wait for others who wait for it. Only quiet within busy is an error, as it would not be alone.
A job that uses no processor time for 5 minutes while a timing waits for it is ended.
The exit code is that of CMD. TERM, INT and HUP go on to CMD and all that it started. TURN_NAME: whose job it is, for tools/queueview.py. For tests: DERUST_LOCKS, a folder in place of target.
What a busy job says is kept for a day in /scratch/derust/output/TICKET.log, for the page; it still goes to the caller as it is."""
# Starting it costs about 15 ms: hence no modules that load many others (re, subprocess), and -IS.
import _thread, fcntl, glob, os, resource, select, signal, stat as modes, sys, time

ENV = dict(v.split(b"=", 1) for v in open("/proc/self/environ", "rb").read().split(b"\0") if b"=" in v)  # os.environ may have been changed by Python itself
get = lambda name, default="": os.fsdecode(ENV.get(name.encode(), b"")) or default
DRAIN, BACK, ROW, AGED, FILL, IDLE, OLD, QUICK, SOON = (int(get("QUIET_" + n, d)) for n, d in (("DRAINS", "1200"), ("BACK", "120"), ("ROW", "2700"), ("AGED", "600"), ("FILL", "300"), ("IDLE", "300"), ("OLD", "1800"), ("QUICK", "30"), ("SOON", "100")))  # the 20 minutes, two for others after 45, the 45, and for busy jobs the 10, the 5, the 5 without work and the 30, and the seconds of those that do not wait; tools/queueview.py has them too
HOME = get("HOME") + "/src/derust"
DIR = get("DERUST_LOCKS", HOME + "/target")
MACHINE = os.uname().nodename
KIND, CMD = os.path.basename(sys.argv[0]), sys.argv[1:]
SAID = "/scratch/derust/output" if os.path.isdir("/scratch/derust") and not get("DERUST_LOCKS") else DIR + "/output"
KEPT = 2 << 20  # bytes of what a job says; of more, the end
LINE = DIR + ("/queue" if KIND == "busy" else "/timings")
SIGNALS = [s for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP) if signal.getsignal(s) != signal.SIG_IGN]  # nohup: not those that the caller ignores


def read(path):
    try:
        with open(path, "rb") as f:
            return f.read()
    except OSError:
        return b""


def cores_of(args):
    """How many cores CMD uses on average, and at most. By target/queue.log of 27 December 2026, which has the processor time of each job: most take about half of what they ask for."""
    words = " ".join(args).split()  # also in `bash -c "TEXT"`
    names = {os.path.basename(w) for w in words}
    number = lambda text: max(int(n) if n.isdigit() else 0 for n in text.split(","))  # `-j 1,8` tries both
    after = lambda *options: [w.partition("=")[2] for w in words if w.startswith(tuple(o + "=" for o in options))] + [b for a, b in zip(words, words[1:]) if a in options]
    if "quick.py" in names:  # its -j is about steps
        return 9, 16
    # Our compiler with -O takes one core nearly all the time, for it is one crate and one unit. (And 3 to 4 GB of memory.) Others have many crates.
    manifest = (after("--manifest-path") or ["Cargo.toml"])[0]
    if "cargo" in names and b'name = "derust"' in read(manifest) and ("check" in words or "--release" in words and "codegen-units" not in " ".join(words)):
        return 1, 4
    said = [number(n) for n in after("-j", "--jobs", "JOBS", "CARGO_BUILD_JOBS")] + [number(w[2:]) for w in words if w.startswith("-j")]
    known = 8 if names & {"cargo", "apps.py"} else 16 if "upstream.py" in names else 4
    most = min(16, number(get("CORES")) or max(said, default=0) or number(get("JOBS")) or known)
    return max(1, round(most * 0.6)), most


def same(command):
    """A command without what differs from one time to the next: numbers, commits, and what comes behind the first words."""
    words = []
    for word in command.split()[:8]:
        parts = "".join(c if c.isalnum() else " " + c + " " for c in word).split(" ")
        words.append("".join("N" if len(p) >= 7 and all(c in "0123456789abcdef" for c in p) else "".join(c for c in p if not c.isdigit()) for p in parts))
    return " ".join(words)


def limit_of(args):
    """The seconds of a `timeout` that it begins with, or 0."""
    if not args or os.path.basename(args[0]) != "timeout":
        return 0
    limit = next((a for a in args[1:] if a[:1].isdigit()), "")
    seconds = limit.rstrip("smhd")
    return int(seconds) * {"m": 60, "h": 3600, "d": 86400}.get(limit[-1], 1) if seconds.isdigit() else 0


def expected(args):
    """So many seconds it may take: the longest of the last three times by the log, of this very command or else of its like, but no more than a `timeout` that it begins with. 0: not known."""
    most = limit_of(args)
    command, name = " ".join(args)[:2000], get("TURN_NAME")
    lines = [line.split("\t") for line in read(DIR + "/queue.log").decode(errors="replace").splitlines()]
    ended = [x for x in lines if len(x) > 8 and x[3].isdigit() and x[4] != "killed"]
    times = [int(x[3]) - int(x[2]) for x in ended if x[7] == command] or [int(x[3]) - int(x[2]) for x in ended if same(x[5]) == same(name) and same(x[7]) == same(command)]
    took = max(times[-3:], default=0) + (1 if times else 0)
    return min(took or most, most or took)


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


waits = False  # for a timing, by `holds_back`


def draw():
    """In the ticket is how many cores CMD uses, if it was given to this machine, and if it waits for a timing."""
    with open(TICKET, "w") as f:
        f.write(str(CORES) + (" given" if get("ON") else "") + (" waits" if waits else "") + (" tests" if TESTS else "") + (" round" if YIELDS else "") + (" fuzz" if FUZZER else ""))


def wants(ticket):
    return int((read(f"{LINE}/{ticket}").split() or [0])[0])


def move_up():
    """After ten minutes it changes its ticket, and after thirty again, so that the names alone say who is before whom."""
    global TICKET
    name = os.path.basename(TICKET)
    waited = time.time() - came(name)
    if LATE:
        rank = None if name.startswith("z") else "z"  # it takes what is left; the other one came when this file did not know that
    elif waited >= AGED and not name.startswith("0") or waited >= OLD and KIND == "busy" and not name.startswith("00"):
        rank = ("000" if waited >= OLD else "0") if KIND == "busy" else ""
    else:
        rank = None
    if rank is not None:
        new = f"{LINE}/{rank}{name.lstrip('z0')}"
        if new != TICKET:
            try:
                os.rename(TICKET, new)
            except FileNotFoundError:  # thrown away by mistake: `first` draws it again
                pass
            TICKET = new


def version():
    """Which file this program is, as it lies there now."""
    try:
        now = os.stat(sys.argv[0])
        return now.st_ino, now.st_mtime_ns
    except OSError:
        return VERSION


def renew():
    """If there is a newer version of this program, one that waits goes on as that: the same process with the same ticket. Else old rules would hold up the line for as long as somebody waits by them."""
    global VERSION
    if version() != VERSION:
        VERSION = version()
        try:
            compile(read(sys.argv[0]), "turn.py", "exec")
        except (SyntaxError, ValueError):
            return
        os.execve(sys.executable, sys.orig_argv, {**ENV, b"TURN_TICKET": os.fsencode(os.path.basename(TICKET))})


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


def ahead():
    """The tickets before its own. One that was thrown away by mistake comes back."""
    if not os.path.exists(TICKET):
        draw()
    return [t for t in living(LINE, ("busy", "quiet")) if t < os.path.basename(TICKET) and b" waits" not in read(f"{LINE}/{t}")]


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


def in_row(at, began):
    """Is a timing that came at that time one of those in a row? Those that were in line when the first of them began."""
    return began and time.time() - began < ROW and at <= began


def elsewhere():
    """Does another machine take the benchmarks? The page's server says so by the time of that file, twice a minute."""
    try:
        return time.time() - os.path.getmtime(DIR + "/elsewhere") < 100
    except OSError:
        return False


def timings():
    """When each timing in line came, and whether it may stop the others: not those that could have gone to the other machine."""
    away = elsewhere()
    return [(came(t), not away or b"given" in read(f"{DIR}/timings/{t}")) for t in living(DIR + "/timings", ("quiet",))]


def drains():
    """May no busy job start, because a timing has waited for long enough or is one of those in a row? Never while there is a file target/no-drain: then a timing waits until the machine is free by itself."""
    if os.path.exists(DIR + "/no-drain"):
        return False
    began, ended = last()
    return any(in_row(at, began) or time.time() - max(at, ended) >= DRAIN and stops for at, stops in timings())


def draining_since():
    """When that began, or now if it is for one of those in a row."""
    began, ended = last()
    line = timings()
    stopping = [at for at, stops in line if stops]
    return time.time() if not stopping or any(in_row(at, began) for at, _ in line) else max(min(stopping), ended) + DRAIN


def rest():
    """Has a round of timings ended just now?"""
    began, ended = last()
    return began and time.time() - ended < BACK


seen = []  # (time, processor time of the machine that was not idle until then), of the last seconds


def look():
    ticks = [int(n) for n in read("/proc/stat").split(b"\n", 1)[0].split()[1:9]]
    seen.append((time.time(), (sum(ticks) - ticks[3] - ticks[4]) / os.sysconf("SC_CLK_TCK")))
    while seen[-1][0] - seen[0][0] > 15:
        del seen[0]


def is_calm(since, given):
    """Is there room for CMD in what the cores really did, in the last 15 seconds or since the last job began? With up to 26 of 32 at work for any job, and with more for one that takes no more than the rest.
    Where so much is given out that it counts on jobs that don't use what they have (`given`: with CMD's), only with up to 20."""
    if get("DERUST_LOCKS") and os.path.exists(DIR + "/calm"):  # for tests
        return read(DIR + "/calm") == b"1" and time.time() - since >= 1
    if TOTAL <= 16 and given > TOTAL * 5 / 4:  # simbox: two quick.py, or three programs of a round. With 31 of 16 cores given out it had a load of 64, and tests ran out of time
        return False
    window = [x for x in seen if x[0] >= since + 2]  # the first two seconds of a job say little
    if len(window) < 2 or window[-1][0] - window[0][0] < 5:
        return False
    return (window[-1][1] - window[0][1]) / (window[-1][0] - window[0][0]) <= (TOTAL * 20 / 32 if given > TOTAL * 3 / 2 else max(TOTAL * 26 / 32, TOTAL - CORES) - KEEP)


def left_of(n):
    """How many seconds the job on this core will still take: what it took before, or if that is not known or over, half as long as it has run, but 2 to 5 minutes."""
    now, end = time.time(), os.stat(f"{DIR}/cores/{n}").st_mtime
    return end - now if end - now > 60 else min(300, max(120, (now - int(read(f"{DIR}/cores/{n}") or now)) / 2))


def take_cores(others, since, early=False, quick=False):
    """Locks as many cores as CMD takes, each a file in target/cores: their numbers and the open files, or None if there are too few. In the file is the time when they were taken.
    `others`: how many those want who are before it. If there are enough for one of them, that one is about to start.
    `since`: all hold back since then, so it may start only beside a job from before that. `early`: and only if it is through before that one is.
    The time of a file is when its job will be through, or 0."""
    slots = TOTAL * 2
    free = [(n, f) for n in range(slots) if (f := lock(f"cores/{n}", fcntl.LOCK_EX)) is not None]
    begun = [int(read(f"{DIR}/cores/{n}") or 0) for n in set(range(slots)) - {n for n, _ in free}]
    memory = int(read("/proc/meminfo").partition(b"MemAvailable:")[2].split()[0]) >> 20
    left = len(free) - (slots - TOTAL) - KEEP
    if begun and left < CORES and is_calm(max(begun), slots - len(free) + CORES):
        left = len(free)
    enough = not begun and not others or CORES <= left < min(others, default=slots + 1) and memory >= 12
    if quick:  # whatever else has been given out: it is gone again before it matters
        enough = CORES <= len(free) - (TOTAL // 2 if TOTAL <= 16 else 0) and (not begun or memory >= 8)
    if since and enough:
        # Those that make way for a timing do not matter for it.
        taken = [n for n in set(range(slots)) - {n for n, _ in free} if os.stat(f"{DIR}/cores/{n}").st_mtime != 1 and int(read(f"{DIR}/cores/{n}") or 0) < since]
        enough = bool(taken)
        if early:
            left = max((left_of(n) for n in taken), default=0)
            enough = enough and (EXPECTED <= left if EXPECTED else left > FILL)
    for _, f in free[CORES if enough else 0 :]:
        os.close(f)
    for _, f in free[:CORES] if enough else ():
        os.ftruncate(f, 0)
        os.pwrite(f, b"%d" % time.time(), 0)
        os.utime(f, (0, 1 if YIELDS else time.time() + EXPECTED if EXPECTED else 0))
    return free[:CORES] if enough else None


def own_place():
    """One round over real programs (TURN_YIELDS=1) has a place at any time, whoever waits, for these programs are the best measure of what is right; and one fuzzer, for they find what no test does. In the order in which they came, so they take turns.
    The lock of that place, or None."""
    kind = b" round" if YIELDS else b" fuzz"
    if any(kind in read(f"{LINE}/{t}") for t in living(LINE, ("busy",)) if t < os.path.basename(TICKET)):
        return None
    return lock("round.lock" if YIELDS else "fuzz.lock", fcntl.LOCK_EX)


def tests_before():
    """For quick.py with FIRST=1, but without LANDING=1: tests of an agent before it hands something in. Only two of them run at a time, in the order in which they came.
    The lock for one of the two places, or None. Those that wait let others pass."""
    global waits
    place = None
    if not any(b" tests" in read(f"{LINE}/{t}") for t in living(LINE, ("busy",)) if t < os.path.basename(TICKET)):
        place = lock("tests.0", fcntl.LOCK_EX)
        if place is None:
            place = lock("tests.1", fcntl.LOCK_EX)
    if waits != (place is None):
        waits = place is None
        draw()
    return place


def holds_back(now):
    """One that takes more than 5 minutes does not begin when a timing would then have to wait for it for more than 5 minutes after its 20, unless it lands something.
    It writes so into its ticket, for others to go ahead of it."""
    global waits
    began, ended = last()
    stopping = [] if os.path.exists(DIR + "/no-drain") else [at for at, stops in timings() if stops]
    late = EXPECTED > FILL and not get("FIRST") and stopping and max(min(stopping), ended) + DRAIN + FILL < now + EXPECTED
    if bool(late) != waits:
        waits = bool(late)
        draw()
    return late


# Everything is decided by the one who has gate.lock.
def start_busy(held):
    """One try: may it start now? What it locks is put into held."""
    look()
    if TESTS:
        held.append(tests_before())
        if held[0] is None:
            return False
    before, since, now = ahead(), 0, time.time()
    place = own_place() if YIELDS or FUZZER else None
    if place is not None:
        held.append(place)
    elif LATE and any(not t.startswith("z") for t in living(LINE, ("busy",))):
        return False
    quick = place is not None or not LATE and 0 < EXPECTED <= (SOON if now - came(os.path.basename(TICKET)) >= 60 else QUICK)
    landing = False
    if drains():
        since, quick = draining_since(), False
        if get("FIRST") and since < now - 1 and now - since < DRAIN:  # what lands does not wait for the others to end, but only for the timings themselves; not without end
            since, landing = 0, True
    elif quick:
        pass
    elif any(t.lstrip("z").startswith("00") for t in before):
        return False
    elif before and now - came(before[0]) >= FILL:
        since = came(before[0]) + FILL
    early = since and (now - since < FILL or not SHORT)
    if not since and not quick and not YIELDS and holds_back(now):
        return False
    held.insert(0, lock("gate.lock", fcntl.LOCK_EX))
    if held[0] is None:
        return False
    cores = take_cores([] if since else [wants(t) for t in before], since, early, quick)
    if cores is None:
        return False
    held += [f for _, f in cores]
    held.append(lock("machine.lock", fcntl.LOCK_SH))
    if held[-1] is None:
        return False
    last(mend=True)
    if YIELDS:
        os.close(held.pop())  # a timing need not wait for it
    return bool(since) or landing or not drains()


idle = {}  # process of a job -> (processor time that it had used, since when)


def end_idle():
    """For a timing for which the machine drains: jobs that do nothing are noted in target/idle, for the page, and after some minutes ended."""
    now = time.time()
    if idle.get("looked", 0) > now - IDLE / 30:
        return
    idle["looked"] = now
    lock, found = os.path.realpath(DIR + "/machine.lock"), []
    for pid in filter(str.isdigit, os.listdir("/proc")):
        args = read(f"/proc/{pid}/cmdline").split(b"\0")
        if not any(os.path.basename(a) == b"busy" for a in args[1:3]):
            continue
        try:
            if not any(os.readlink(f"/proc/{pid}/fd/{f}") == lock for f in os.listdir(f"/proc/{pid}/fd")):
                continue  # it waits, or is a helper of one
        except OSError:
            continue
        # One whose job has ended, but not itself, has no scope any more, and works as little.
        scope = glob.glob(f"/sys/fs/cgroup/user.slice/user-{os.getuid()}.slice/user@{os.getuid()}.service/**/busy-{pid}-*.scope/cpu.stat", recursive=True)
        used = int(read(scope[0]).split()[1]) / 1e6 if scope else 0
        before, since = idle.get(pid, (-1, now))
        idle[pid] = (before, since) if abs(used - before) < 0.05 else (used, now)
        if now - idle[pid][1] >= IDLE * 0.4:
            found.append(f"{pid} {idle[pid][1]:.0f}")
        if now - idle[pid][1] >= IDLE:
            for file in glob.glob(f"{SAID}/*.{pid}.log"):
                with open(file, "a") as f:
                    f.write(f"\n== ended by the queue at {time.strftime('%H:%M')}: no processor time for {IDLE} s while a benchmark waited for it\n")
            os.kill(int(pid), signal.SIGTERM)
            idle[pid] = (used, now)
    with open(DIR + "/idle", "w") as f:
        f.write("\n".join(found))


def start_quiet(held):
    held.append(lock("gate.lock", fcntl.LOCK_EX) if not ahead() else None)
    if held[0] is None:
        return False
    machine = lock("machine.lock", fcntl.LOCK_EX)
    if machine is None and drains():
        end_idle()
        until = time.time() + 2  # then others have the gate for a moment, as a short job may start
        while machine is None and time.time() < until:
            pause(0.1)
            machine = lock("machine.lock", fcntl.LOCK_EX)
    held.append(machine)
    if machine is None:
        return False
    # It has the machine, and gives it back if a round has just ended, to which it did not belong, and others wait.
    began, ended = last(mend=True)
    if not drains() and rest() and living(DIR + "/queue", ("busy", "quiet")):
        return False
    note(began if in_row(came(os.path.basename(TICKET)), began) else int(time.time()), 0)
    return True


SCOPES = f"/sys/fs/cgroup/user.slice/user-{os.getuid()}.slice/user@{os.getuid()}.service/app.slice"
PAUSED = f"{DIR}/paused/{os.getpid()}"  # so many seconds a job has stood still, for its own limits of time
still = {"since": 0, "sum": 0, "looked": time.time()}


def make_way(unit):
    """For a job that yields, every second: it stands still while a timing runs, as those of tools/dev.py do."""
    machine, now = lock("machine.lock", fcntl.LOCK_SH), time.time()
    if machine is not None:
        os.close(machine)
    running = machine is None or bool(timings()) and now - last()[1] < 3
    if running and not still["since"]:
        hold(unit, "1")
        still["since"] = now
    elif still["since"]:
        # Written before it goes on: then its limits may have run out.
        os.makedirs(DIR + "/paused", exist_ok=True)
        with open(PAUSED, "w") as f:
            f.write(str(still["sum"] + now - still["since"] + 1))
        if not running:
            still["sum"] += now - still["since"] + 1
            still["since"] = 0
            hold(unit, "0")


def hold(units, how):
    """Jobs stand still while a timing runs: how "1", and go on after it: "0"."""
    for path in glob.glob(f"{SCOPES}/{units}.scope/cgroup.freeze"):
        try:
            with open(path, "r+") as f:
                f.write(how)
        except OSError:  # it has ended
            pass


def log(code=""):
    """A line in target/queue.log when CMD starts, and the same with the time and the exit code when it ends (`killed` if this program was told to end; no second line after kill -9).
    Last are its cores and the seconds of processor time that it took: if that is far less than its time times its cores, it should ask for fewer."""
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    used = usage.ru_utime + usage.ru_stime
    parts = [os.path.basename(TICKET), KIND, START, int(time.time()) if code != "" else "", code, get("TURN_NAME"), FOLDER, " ".join(CMD)[:2000], CORES, round(used) if code != "" else ""]
    try:
        with open(DIR + "/queue.log", "ab", 0) as f:
            f.write(os.fsencode("\t".join(" ".join(str(p).replace("\t", " ").split("\n")) for p in parts) + "\n"))
    except OSError:
        pass


def cut_log():
    """A timing is alone on the machine, so nobody else can write to the log while it is cut."""
    lines = read(DIR + "/queue.log").splitlines(True)
    if len(lines) > 4000:
        with open(DIR + "/queue.log.new", "wb") as f:
            f.writelines(lines[-4000:])
        os.replace(f.name, DIR + "/queue.log")


class Copy:
    """What a busy job writes into pipes goes to the caller through a process of its own, which keeps a copy. stdout and stderr stay apart, or one if they are one.
    If the caller stops reading, the job is told by SIGPIPE as ever. Files get no copy, only a link to them. A timing is left alone: nothing may run beside it."""

    def __init__(self):
        self.streams, self.ends, self.child = {}, {}, 0
        try:
            os.makedirs(SAID, exist_ok=True)
            self.path = f"{SAID}/{os.path.basename(TICKET)}.log"
            for fd in (1, 2):
                self.look(fd)
            if KIND == "quiet":
                self.streams = {}
            if self.streams:
                self.log = os.open(self.path if not os.path.islink(self.path) else self.path[:-3] + "err", os.O_RDWR | os.O_CREAT | os.O_APPEND, 0o664)
                self.start()
        except OSError:  # no room, or a pipe that is closed: then the job simply writes to the caller
            self.streams, self.ends = {}, {}

    def look(self, fd):
        try:
            what = os.fstat(fd)
        except OSError:
            return
        if modes.S_ISFIFO(what.st_mode) or modes.S_ISSOCK(what.st_mode):
            self.streams.setdefault((what.st_dev, what.st_ino), []).append(fd)
        elif modes.S_ISREG(what.st_mode) and not os.path.islink(self.path):
            file = os.readlink(f"/proc/self/fd/{fd}")
            if file.startswith((os.path.realpath(HOME) + "/", "/scratch/")):
                os.symlink(file, self.path)

    def start(self):
        self.ends = {tuple(fds): os.pipe() for fds in self.streams.values()}
        told, self.tell = os.pipe()
        self.heard, hear = os.pipe()
        self.child = os.fork()
        if self.child:
            os.close(told)
            os.close(hear)
            os.close(self.log)
            return
        try:
            for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP, signal.SIGQUIT):  # it ends when nobody writes any more: a job that is told to end may still say something
                signal.signal(s, signal.SIG_IGN)
            wanted = {told, hear, self.log, *(end[0] for end in self.ends.values()), *(fds[0] for fds in self.ends)}
            for fd in range(256):
                if fd not in wanted:
                    try:
                        os.close(fd)
                    except OSError:
                        pass
            self.writes, self.size, left = _thread.allocate_lock(), 0, []
            for fds, (end, _) in self.ends.items():
                left.append(_thread.allocate_lock())
                left[-1].acquire()
                _thread.start_new_thread(self.pass_on, (end, fds[0], told, hear, left[-1]))
            for lock in left:
                lock.acquire()
        finally:
            os._exit(0)

    def pass_on(self, end, to, told, hear, done):
        """From the job to the caller, until nobody has the pipe any more. When CMD has ended (`told`), it says so once all that was written is through."""
        wait, asked = select.poll(), False
        wait.register(end, select.POLLIN)
        wait.register(told, select.POLLIN)
        try:
            while True:
                if end not in [fd for fd, _ in wait.poll()]:
                    asked = True
                    wait.unregister(told)
                    self.say(hear)
                    continue
                data = os.read(end, 1 << 16)
                if not data:
                    break
                self.write(to, data)
                self.keep(data)
        except OSError:  # nobody reads
            pass
        finally:
            os.close(end)
            os.close(to)
            if not asked:
                self.say(hear)
            done.release()

    def say(self, hear):
        try:
            os.write(hear, b".")
        except OSError:  # this program was killed, and its job goes on
            pass

    def write(self, to, data):
        while data:
            try:
                data = data[os.write(to, data) :]
            except BlockingIOError:
                room = select.poll()
                room.register(to, select.POLLOUT)
                room.poll()

    def keep(self, data):
        with self.writes:
            try:
                os.write(self.log, data)
                self.size += len(data)
                if self.size > KEPT:
                    end = os.pread(self.log, KEPT // 2, self.size - KEPT // 2)
                    file = os.readlink(f"/proc/self/fd/{self.log}")
                    new = os.open(file + ".new", os.O_RDWR | os.O_CREAT | os.O_TRUNC | os.O_APPEND, 0o664)
                    os.write(new, end)
                    os.replace(file + ".new", file)
                    os.close(self.log)
                    self.log, self.size = new, len(end)
            except OSError:
                pass

    def give(self):
        """In CMD, before it begins."""
        for fds, (_, end) in self.ends.items():
            for fd in fds:
                os.dup2(end, fd)

    def close(self):
        for ends in self.ends.values():
            for end in ends:
                os.close(end)

    def finish(self, got):
        """Waits until all that CMD has said is with the caller: what comes after this program must not overtake it. What CMD has left behind may go on writing.
        After a signal (`got`) for two seconds at most, as the caller may not read any more."""
        if self.child:
            os.close(self.tell)
            wait, missing, since = select.poll(), len(self.ends), time.time()
            wait.register(self.heard, select.POLLIN)
            while missing > 0 and not (got and time.time() - since > 2):
                if wait.poll(100):
                    words = os.read(self.heard, missing)
                    if not words:  # that process is gone
                        break
                    missing -= len(words)
                elif more := signal.sigtimedwait(SIGNALS, 0):
                    die(more.si_signo)


def forget_old():
    """Removes what jobs have said more than a day ago. Now and then is enough."""
    if os.getpid() % 16 == 0:
        try:
            for file in os.scandir(SAID):
                if time.time() - file.stat(follow_symlinks=False).st_mtime > 86400:
                    leave(file.path)
        except OSError:
            pass


def run(copy):
    """Starts CMD, with the signals as this program got them. Its process, and the name that systemd gave to it and all that it starts."""
    unit, command = f"busy-{os.getpid()}-{time.time_ns()}" + ("-yields" if YIELDS else ""), CMD
    if KIND == "busy":
        # A program that runs away must not take the whole machine with it (leaf, 2026-12-25): 40 % of the memory, all its processes together, and no swap.
        # It has a name of its own: the usual one is made from the process id, which CMD keeps, so a `systemd-run` in CMD would fail.
        # Not `ulimit -v`: the compiler reserves 32 GB of addresses that it never uses. TURN_WEIGHT: its share of the processors when there are too few, by its cores for others.
        limits = ["MemoryMax=" + get("TURN_MEMORY", "40%"), "MemorySwapMax=0", "CPUWeight=" + get("TURN_WEIGHT", str(10 * CORES)), f"CPUQuota={100 * MOST}%", "OOMPolicy=continue"]
        command = ["systemd-run", "--user", "--scope", "-q", "--collect", "--unit=" + unit, *(a for limit in limits for a in ("-p", limit)), *CMD]
    ENV[b"CORES"] = b"%d" % MOST
    ENV[b"MACHINE"] = MACHINE.encode()
    ENV[b"TURN_HELD"] = os.fsencode(f"{KIND} {os.getpid()}")
    if YIELDS:
        ENV[b"TURN_PAUSED"] = os.fsencode(PAUSED)
    if KIND == "busy":
        ENV.setdefault(b"PYTHONUNBUFFERED", b"1")  # else ours say nothing until the end when they write into a pipe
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
        copy.give()
        try:
            os.execvpe(command[0], command, ENV)
        except OSError as error:
            if error.errno == 8:  # a script without #!
                os.execve("/bin/sh", ["sh", *command], ENV)
            os.write(2, os.fsencode(f"{KIND}: {command[0]}: {error.strerror}\n"))
            os._exit(127 if error.errno == 2 else 126)
    except Exception as error:
        os.write(2, os.fsencode(f"{KIND}: {error!r}\n"))
    finally:
        os._exit(126)


def within():
    """If this is called within a job, runs CMD in the place of that. Not if that job has ended: then the variable is only a leftover."""
    held, _, pid = get("TURN_HELD").partition(" ")
    args = read(f"/proc/{pid}/cmdline").split(b"\0")
    if not pid or not any(os.path.basename(a) == held.encode() for a in args[1:3]):
        return
    if KIND == "quiet" and held != "quiet":
        sys.exit(f"quiet: within a job of `{held}` a timing is not alone, and it would wait for that job for ever")
    restore()
    try:
        os.execvpe(CMD[0], CMD, ENV)
    except OSError as error:
        os.write(2, os.fsencode(f"{KIND}: {CMD[0]}: {error.strerror}\n"))
        os._exit(127 if error.errno == 2 else 126)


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
            os.dup2(os.open("/dev/null", os.O_WRONLY), 1)
            os.dup2(1, 2)
            os.closerange(3, 256)
            restore()
            # Not under the name of this program: who ends that by its name (pkill -f) must not hit this one too, or the signal would seem to be for all.
            os.execv("/bin/cat", ["cat"])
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
    """Waits until CMD has ended, and passes signals on: its status, and the last signal. The cores stay taken until all that it started has ended too, or a timing would begin beside it."""
    watch, got, pids, late = watcher(), None, set(), 0
    while True:
        if YIELDS:
            make_way(unit)
        event = signal.sigtimedwait([*SIGNALS, signal.SIGCHLD], 1) if late or YIELDS else signal.sigwaitinfo([*SIGNALS, signal.SIGCHLD])
        sig = event.si_signo if event else None
        if late and time.time() > late:  # it was told with the whole group ten seconds ago, or so it seemed
            late, pids = 0, family(child, unit, pids)
            tell(got, pids)
        if sig not in (None, signal.SIGCHLD):
            got, pids = sig, family(child, unit, pids)
            time.sleep(0.3)
            whole = os.waitpid(watch[0], os.WNOHANG)[0]
            tell(sig, pids, os.getpgrp() if whole else None)
            hold(unit, "0")
            late = time.time() + 10 if whole else 0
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
if get("ON", MACHINE) != MACHINE:
    sys.exit(f"{KIND}: this job was given to {get('ON')} (ON), and this is {MACHINE}")
within()
signal.pthread_sigmask(signal.SIG_BLOCK, [*SIGNALS, signal.SIGCHLD])
signal.signal(signal.SIGCHLD, signal.SIG_DFL)
os.makedirs(DIR + "/timings", exist_ok=True)
os.makedirs(DIR + "/cores", exist_ok=True)
TOTAL = int(get("TURN_CORES", str(os.cpu_count())))  # another number is for tests
CORES, MOST = (min(TOTAL, n) for n in cores_of(CMD)) if KIND == "busy" else (TOTAL, TOTAL)
EXPECTED = expected(CMD) if KIND == "busy" else 0
SHORT = 0 < EXPECTED <= FILL
# What can wait: fuzzers do not say so themselves.
# CHECK=1: this one decides about a hash and is a test like others, but for five minutes at most.
FUZZER = KIND == "busy" and not get("FIRST") and not get("CHECK") and (get("TURN_NAME") == "fuzzall" or any("fuzz" in os.path.basename(a) and a.endswith((".py", ".sh")) for a in CMD))
LATE = KIND == "busy" and not get("FIRST") and (bool(get("LATER")) or FUZZER)
if get("CHECK") and not (os.path.basename(CMD[0]) == "timeout" and 0 < limit_of(CMD) <= 300):
    sys.exit("busy: CHECK=1 is for what ends within five minutes: CHECK=1 busy timeout 300 CMD")
TESTS = KIND == "busy" and bool(get("FIRST")) and not get("LANDING") and any(os.path.basename(a) == "quick.py" for a in CMD)  # see `tests_before`
YIELDS = KIND == "busy" and get("TURN_YIELDS") == "1"  # it is frozen while a timing runs, see `make_way`
if YIELDS:
    CORES, MOST = (2, 4) if TOTAL <= 16 else (4, 6)
if FUZZER:
    CORES, MOST = min(CORES, 3), min(MOST, 4)
KEEP = 0 if get("FIRST") else TOTAL * 8 // 32
FOLDER = folder()
TICKET = LINE + "/" + ("z" if LATE or KIND == "quiet" and get("LATER") else "") + (("00" if get("FIRST") else "") + ("0" if is_build(CMD) or get("LANDING") else "") if KIND == "busy" else "") + f"{time.time_ns()}.{os.getpid()}"
VERSION = (0, 0)
VERSION = version()
if (old := ENV.pop(b"TURN_TICKET", b"").decode()).endswith(f".{os.getpid()}"):  # see `renew`
    TICKET = f"{LINE}/{old}"
draw()
while not (start_busy if KIND == "busy" else start_quiet)(held := []):
    for f in held:
        if f is not None:
            os.close(f)
    pause(0.5)
    move_up()
    renew()
START = int(time.time())
if KIND == "quiet":  # its times cannot be compared with those of another machine
    model = next((line.partition(b":")[2].strip().decode() for line in read("/proc/cpuinfo").splitlines() if line.startswith(b"model name")), "")
    print(f"quiet: on {MACHINE}, {model}", file=sys.stderr, flush=True)
leave(TICKET)
os.close(held[0])  # the gate; its cores and the machine stay taken until this program ends
if KIND == "quiet":
    cut_log()
    hold("dev-*", "1")
    hold("busy-*-yields", "1")
    time.sleep(0.2)
log()
forget_old()
copy = Copy()
job = run(copy)
copy.close()
status, got = attend(*job)
copy.finish(got)
if YIELDS and os.path.exists(PAUSED):
    os.remove(PAUSED)
number = status & 127
# After a signal it ends by that, as if it had not caught it; after INT only if CMD did.
killed = got and (got != signal.SIGINT or number == got or status >> 8 == 130)
if KIND == "quiet":
    hold("dev-*", "0")  # those that yield do that themselves, for their count of it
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
