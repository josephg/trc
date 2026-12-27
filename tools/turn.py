#!/usr/bin/python3 -IS
"""tools/turn.py is ~/src/derust/busy and ~/src/derust/quiet on the machines for tests and timings: see tools/host.sh.
busy CMD, by four rules:
  1. A landing (LANDING=1) is before all others.
  2. What takes a minute at most, by the last three such jobs or its own `timeout`, starts at once.
  3. All others start in the order in which they came, as soon as there are cores for the next one. It counts with the cores that such jobs have really used, by target/queue.log, and as many are given out as
     the machine has threads, and a tenth more. 12 GB of memory stay free.
  4. What can wait (LATER=1: rounds over real programs, fuzzers) starts when nobody else is in line. But one round (TURN_YIELDS=1) has a place at any time.
  CORES=N busy CMD: no more than N, by a quota. Else that is guessed by CMD (`cores_of`), 16 at most. CMD finds the number in CORES, and the name of the machine in MACHINE.
quiet CMD: a timing. It is alone on the machine, and waits until that is so by itself. Jobs with TURN_YIELDS=1 and those of tools/dev.py do not count: they stand still while it runs (the file $TURN_PAUSED says for how
  many seconds, for what has limits of time).
ON=NAME: this job is for that machine; elsewhere it is refused.
busy or quiet within a job runs CMD at once, in the place of that job. Only quiet within busy is an error, as it would not be alone.
Nobody has to clear anything away: all follows from the files of living processes in target/queue, target/timings and target/running, and from locks.
The exit code is that of CMD. TERM, INT and HUP go on to CMD and all that it started. TURN_NAME: whose job it is, for tools/queueview.py. For tests: DERUST_LOCKS, a folder in place of target.
What a job says is kept for a day in /scratch/derust/output/TICKET.log, for the page; it still goes to the caller as it is.
(What this file did until 28 December 2026, with timings that have the machine drained for them: git tag queue-of-many-rules.)"""
# Starting it costs about 15 ms: hence no modules that load many others (re, subprocess), and -IS.
import _thread, fcntl, glob, os, resource, select, signal, stat as modes, sys, time

ENV = dict(v.split(b"=", 1) for v in open("/proc/self/environ", "rb").read().split(b"\0") if b"=" in v)  # os.environ may have been changed by Python itself
get = lambda name, default="": os.fsdecode(ENV.get(name.encode(), b"")) or default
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
    if os.path.basename(args[0]) != "timeout":
        return 0
    limit = next((a for a in args[1:] if a[:1].isdigit()), "")
    seconds = limit.rstrip("smhd")
    return int(seconds) * {"m": 60, "h": 3600, "d": 86400}.get(limit[-1], 1) if seconds.isdigit() else 0


def before_this(args, name):
    """[(seconds, cores that it really used)] of the last three such jobs in the log."""
    command, found = " ".join(args)[:2000], []
    for line in reversed(read(DIR + "/queue.log").decode(errors="replace").splitlines()):
        x = line.split("\t")
        if len(x) > 9 and x[3].isdigit() and x[4] != "killed" and x[9].isdigit() and (x[7] == command or same(x[5]) == same(name) and same(x[7]) == same(command)):
            seconds = max(1, int(x[3]) - int(x[2]))
            found.append((seconds, int(x[9]) / seconds))
            if len(found) == 3:
                break
    return found


def living(folder, kinds):
    """The files there of processes that live, in order; others are thrown away. A process may have the number of a dead one, so its kind has to fit."""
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


def draw():
    """In the ticket is with how many cores CMD counts, for the page."""
    with open(TICKET, "w") as f:
        f.write(f"{max(1, round(USES))}" + (" given" if get("ON") else "") + (" round" if ROUND else ""))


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
    return [t for t in living(LINE, (KIND,)) if t < os.path.basename(TICKET)]


# Everything is decided by the one who has gate.lock.
def start_busy(held):
    """One try: may it start now? What it locks is put into held."""
    before, place = ahead(), None
    if ROUND and not any(b" round" in read(f"{LINE}/{t}") for t in before):
        place = lock("round.lock", fcntl.LOCK_EX)
        held.append(place)
    if before and not SHORT and place is None:
        return False
    held.insert(0, lock("gate.lock", fcntl.LOCK_EX))
    if held[0] is None:
        return False
    running = living(RUNNING, ("busy",))
    given = sum(float(read(f"{RUNNING}/{t}") or 0) for t in running)
    memory = int(read("/proc/meminfo").partition(b"MemAvailable:")[2].split()[0]) >> 20
    if running and (memory < 12 or given + USES > THREADS * 1.1 and not SHORT and place is None):
        return False
    machine = lock("machine.lock", fcntl.LOCK_SH)
    if machine is None:
        return False  # a timing runs
    if ROUND:
        os.close(machine)  # a timing need not wait for it
    else:
        held.append(machine)
    with open(f"{RUNNING}/{os.path.basename(TICKET)}", "w") as f:
        f.write(f"{USES:.1f}")
    return True


def start_quiet(held):
    held.append(None if ahead() else lock("gate.lock", fcntl.LOCK_EX))
    held.append(held[0] and lock("machine.lock", fcntl.LOCK_EX))
    if held[1] is None:
        return False
    note(int(time.time()), 0)
    return True


def note(began, ended):
    """Writes timings.last, as a whole: when the last timing began and ended, or 0 while it runs."""
    with open(f"{DIR}/timings.last.{os.getpid()}", "w") as f:
        f.write(f"{began} {ended}\n")
    os.replace(f.name, DIR + "/timings.last")


SCOPES = f"/sys/fs/cgroup/user.slice/user-{os.getuid()}.slice/user@{os.getuid()}.service/app.slice"
PAUSED = f"{DIR}/paused/{os.getpid()}"  # so many seconds a job has stood still, for its own limits of time
still = {"since": 0, "sum": 0, "looked": time.time()}


def make_way(unit):
    """For a round, every second: it stands still while a timing runs, as jobs of tools/dev.py do."""
    machine, now = lock("machine.lock", fcntl.LOCK_SH), time.time()
    if machine is not None:
        os.close(machine)
    if machine is None and not still["since"]:
        hold(unit, "1")
        still["since"] = now
    elif still["since"]:
        # Written before it goes on: then its limits may have run out.
        os.makedirs(DIR + "/paused", exist_ok=True)
        with open(PAUSED, "w") as f:
            f.write(str(still["sum"] + now - still["since"] + 1))
        if machine is not None:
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


def used():
    """Seconds of processor time of the job until now. By its cgroup, as long as that is there: what runs in a sandbox with processes of its own is not counted by its parent."""
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    seen = read(f"/sys/fs/cgroup{family.scope}/cpu.stat").split()
    used.most = max(used.most, usage.ru_utime + usage.ru_stime, int(seen[1]) / 1e6 if seen else 0)
    return used.most


used.most = 0


def log(code=""):
    """A line in target/queue.log when CMD starts, and the same with the time and the exit code when it ends (`killed` if this program was told to end; no second line after kill -9).
    Last are the cores that it counted with, and the seconds of processor time that it took: by these the next such job counts."""
    parts = [os.path.basename(TICKET), KIND, START, int(time.time()) if code != "" else "", code, get("TURN_NAME"), FOLDER, " ".join(CMD)[:2000], max(1, round(USES)), round(used()) if code != "" else ""]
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
    unit, command = f"busy-{os.getpid()}-{time.time_ns()}" + ("-yields" if ROUND else ""), CMD
    if KIND == "busy":
        # A program that runs away must not take the whole machine with it (leaf, 2026-12-25): 40 % of the memory, all its processes together, and no swap.
        # It has a name of its own: the usual one is made from the process id, which CMD keeps, so a `systemd-run` in CMD would fail.
        # Not `ulimit -v`: the compiler reserves 32 GB of addresses that it never uses. TURN_WEIGHT: its share of the processors when there are too few, by its cores for others.
        limits = ["MemoryMax=" + get("TURN_MEMORY", "40%"), "MemorySwapMax=0", "CPUWeight=" + get("TURN_WEIGHT", str(10 * CORES)), f"CPUQuota={100 * MOST}%", "OOMPolicy=continue"]
        command = ["systemd-run", "--user", "--scope", "-q", "--collect", "--unit=" + unit, *(a for limit in limits for a in ("-p", limit)), *CMD]
    ENV[b"CORES"] = b"%d" % MOST
    ENV[b"MACHINE"] = MACHINE.encode()
    ENV[b"TURN_HELD"] = os.fsencode(f"{KIND} {os.getpid()}")
    if ROUND:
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
        if ROUND:
            make_way(unit)
        event = signal.sigtimedwait([*SIGNALS, signal.SIGCHLD], 1 if late or ROUND else 3)
        family(child, unit) if family.scope == "/none" else used()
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
RUNNING = DIR + "/running"
for name in ("timings", "queue", "running"):
    os.makedirs(f"{DIR}/{name}", exist_ok=True)
THREADS = int(get("TURN_CORES", str(os.cpu_count())))  # another number is for tests
CORES, MOST = (min(THREADS, n) for n in cores_of(CMD)) if KIND == "busy" else (THREADS, THREADS)
ROUND = KIND == "busy" and get("TURN_YIELDS") == "1"
if ROUND:  # it has its place at any time, so it has to be small
    MOST = min(MOST, THREADS // 5)
LIKE = before_this(CMD, get("TURN_NAME")) if KIND == "busy" else []
LIMIT = limit_of(CMD)
SHORT = 0 < min(max((seconds for seconds, _ in LIKE), default=LIMIT), LIMIT or 9**9) <= 60
# Of a job that is not known the guess of `cores_of` was twice too high (229 of them, 28 December 2026).
USES = min(MOST, max(0.5, sum(cores for _, cores in LIKE) / len(LIKE))) if LIKE else CORES / 2 if KIND == "busy" else THREADS
FOLDER = folder()
TICKET = LINE + "/" + ("0" if get("LANDING") else "z" if get("LATER") else "") + f"{time.time_ns()}.{os.getpid()}"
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
    renew()
START = int(time.time())
if KIND == "quiet":  # its times cannot be compared with those of another machine
    model = next((line.partition(b":")[2].strip().decode() for line in read("/proc/cpuinfo").splitlines() if line.startswith(b"model name")), "")
    print(f"quiet: on {MACHINE}, {model}", file=sys.stderr, flush=True)
leave(TICKET)
os.close(held[0])  # the gate; the machine stays taken until this program ends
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
if ROUND and os.path.exists(PAUSED):
    os.remove(PAUSED)
number = status & 127
# After a signal it ends by that, as if it had not caught it; after INT only if CMD did.
killed = got and (got != signal.SIGINT or number == got or status >> 8 == 130)
if KIND == "quiet":
    hold("dev-*", "0")  # those that yield do that themselves, for their count of it
    try:
        note(START, int(time.time()))
    except OSError:  # a full disk must not change the exit code; then it is as after kill -9
        pass
log("killed" if killed else 128 + number if number else status >> 8)
leave(f"{RUNNING}/{os.path.basename(TICKET)}")
if killed:
    die(got)
if number not in (0, signal.SIGINT, signal.SIGPIPE):
    print(f"{KIND}: ended by signal {number}: {' '.join(CMD)[:200]}", file=sys.stderr)
sys.exit(128 + number if number else status >> 8)
