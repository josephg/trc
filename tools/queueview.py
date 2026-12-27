#!/usr/bin/env python3
"""A page to watch the queues of the machines for tests (tools/turn.py): what runs, what waits and why, what is done.
Runs on that machine, for 127.0.0.1 alone; tools/queueview.sh starts it and opens the way to it. queueview.py [PORT]"""
import functools, glob, http.server, json, os, re, shutil, socket, sys, threading, time, urllib.parse

DIR = os.path.realpath(os.environ.get("DERUST_LOCKS") or os.path.expanduser("~/src/derust/target"))  # on simbox behind a link
# As in tools/turn.py: seconds until a timing that waits stops the others, and those that timings have in a row, and until short jobs start all the same.
DRAIN, ROW, FILL = (int(os.environ.get("QUIET_" + n) or d) for n, d in (("DRAINS", 1200), ("ROW", 2700), ("FILL", 300)))
HOME = os.path.realpath(os.path.expanduser("~/src/derust"))
SAID = "/scratch/derust/output" if os.path.isdir("/scratch/derust") and not os.environ.get("DERUST_LOCKS") else DIR + "/output"  # as in tools/turn.py
END = 60000  # bytes of an output that are shown first
RUNS = DIR + "/queueview.runs.json"  # runs over many programs, for a day after their end, also when this server starts again
NAMES = [("engine", r"engine-work|derust-engine"), ("opt", r"o3|opt"), ("optimiser and fuzzers", r"bugs|apps"), ("borrow checker", r"bck.*|borrow.*"),
         ("messages", r"json1.*|upstream"), ("threads", r"threads"), ("idiom", r"idiom"), ("landing and hourly run", r"next.*|builds")]


def read(path):
    """The text of a file, or nothing: processes come and go while we look."""
    try:
        with open(path, errors="replace") as f:
            return f.read()
    except OSError:
        return ""


def link(path):
    try:
        return os.readlink(path)
    except OSError:
        return ""


def whose(name, folder, command, ticket):
    """Whose job it is: the name it was given, or a guess from its folder, then from the paths in its command."""
    if name:
        return name
    if re.search(r"\bquick\.py\b", command):  # FIRST=1 for turn.py
        return "tests before a landing" if ticket.startswith("00") else "tests of a branch"
    for text in (folder, command):
        for who, pattern in NAMES:
            if re.search(rf"(^|[/\s=])({pattern.replace('.*', '[^/ ]*')})(/|\s|$)", text):
                return who
    own = re.search(r"/derust/(?:target/)?([^/]+)", folder)
    return own[1] if own else os.path.basename(folder) or "?"


def shorten(command):
    """What tells a command from others: no time limit, no interpreter, no folders."""
    command = re.sub(r"^(\S*/)?timeout (-\S+ )*\S+ ", "", command)
    command = re.sub(r"^(\S*/)?python3 (?=\S*\.py)", "", command)
    return re.sub(r"(?<!\S)\S*/(?=[^/\s])", "", command)


@functools.lru_cache(4096)
def built_there(folder, command):
    """Which of our compilers a `cargo build` makes, as well as the folder tells: the commit by its name, or by git, or only where it is."""
    manifest = os.path.join(folder, (re.findall(r"--manifest-path[ =](\S+)", command) or ["Cargo.toml"])[-1])
    if 'name = "derust"' not in read(manifest):
        return ""
    commit = re.search(r"(?:builds/|quick/|source\.)([0-9a-f]{8})", manifest)
    if commit:
        return f" (derust, commit {commit[1]})"
    root = os.path.dirname(os.path.dirname(os.path.realpath(manifest)))
    head = read(root + "/.git/HEAD").strip()
    if head:
        return f" (derust, branch {head[16:]})" if head.startswith("ref: refs/heads/") else f" (derust, commit {head[:8]})"
    return f" (derust, sources in {root.replace(HOME + '/', '').replace('/scratch/derust/', '')})"


def job(kind, folder, command, name="", ticket="", cores="", **more):
    build = re.search(r"\bcargo (\+\S+ )?build\b", command)
    label = "timing alone" if kind == "quiet" else "build" if build else "busy"
    more.setdefault("id", "")
    return dict(kind=label, who=whose(name, folder, command, ticket), short=shorten(command) + (built_there(folder, command) if build else ""), command=command, folder=folder, cores=int(cores) if cores.isdigit() else 0, **more)


def born(pid):
    """When a process began, and its parent."""
    stat = read(f"/proc/{pid}/stat").rpartition(")")[2].split()
    return (float(stat[19]) / os.sysconf("SC_CLK_TCK") + time.time() - float(read("/proc/uptime").split()[0]), stat[1]) if stat else (time.time(), "")


def given_name(pid):
    """TURN_NAME: only this one variable is taken from the environment of a process."""
    return next((v[10:] for v in read(f"/proc/{pid}/environ").split("\0") if v.startswith("TURN_NAME=")), "")


def scripts():
    """The processes that are turn.py for this queue: PID -> its kind, command, folder, the name it was given."""
    found = {}
    for pid in filter(str.isdigit, os.listdir("/proc")):
        args = read(f"/proc/{pid}/cmdline").split("\0")[:-1]
        at = next((i for i, a in enumerate(args[:3]) if os.path.basename(a) in ("busy", "quiet")), 0)
        if at and re.match(r"python3|bash", os.path.basename(args[0])):
            since, parent = born(pid)
            found[pid] = dict(kind=os.path.basename(args[at]), command=" ".join(args[at + 1:]), folder=link(f"/proc/{pid}/cwd"), parent=parent, born=since)
            found[pid]["name"] = given_name(pid)
    # Its own children look the same until they become another program.
    return {p: s for p, s in found.items() if s["command"] != found.get(s["parent"], {}).get("command")}


def holds(pid, name):
    """Has it that lock file open?"""
    try:
        return any(link(f"/proc/{pid}/fd/{f}") == f"{DIR}/{name}" for f in os.listdir(f"/proc/{pid}/fd"))
    except OSError:
        return False


def has_cores(pid):
    """Has it some of the cores? A round over real programs does not hold machine.lock, for it makes way for a timing."""
    try:
        return any(link(f"/proc/{pid}/fd/{f}").startswith(DIR + "/cores/") for f in os.listdir(f"/proc/{pid}/fd"))
    except OSError:
        return False


def children(pid):
    """The command and the begin of each child."""
    pids = read(f"/proc/{pid}/task/{pid}/children").split()
    return [(read(f"/proc/{p}/cmdline").replace("\0", " ").strip(), born(p)[0]) for p in pids]


def arrival(ticket):
    """When a ticket was drawn; its name is [z][00][0]NANOSECONDS.PID."""
    return int(ticket.split(".")[0].lstrip("z0") or 0) / 1e9


def logged():
    """The log: jobs that have ended, newest first, and those that have only started, by process."""
    started, done = {}, []
    for line in read(DIR + "/queue.log").splitlines()[-4000:]:
        part = line.split("\t")
        if len(part) in (8, 9, 10) and part[2].isdigit():
            ticket, kind, start, end, code, name, folder, command, cores, cpu = (part + ["", ""])[:10]
            record = job(kind, folder, command, name, ticket, cores, id=ticket, arrived=arrival(ticket), start=int(start), end=int(end or 0), code=code, cpu=int(cpu or 0))
            if end:
                started.pop(ticket, None)
                done.append(record)
            else:
                started[ticket] = record
    return started, done


def lane(now):
    """The jobs of tools/dev.py, beside the line, and how many there were in the last hours."""
    found = []
    for path in sorted(glob.glob(DIR + "/lane/*.json")):
        try:
            note = json.loads(read(path))
        except ValueError:
            continue
        if os.path.isdir(f"/proc/{note['pid']}"):
            state = "waits for a benchmark" if not note["start"] else "stands still for a benchmark" if note.get("frozen") else "runs"
            found.append(dict(who=note["name"], short=shorten(note["command"]), command=note["command"], state=state, seconds=now - (note["start"] or note["asked"]) - note.get("paused", 0)))
    ended = [line.split("\t") for line in read(DIR + "/dev.log").splitlines()[-4000:]]
    ended = [x for x in ended if len(x) > 6 and int(x[2]) > now - WHO_HOURS * 3600]
    return dict(jobs=found, count=len(ended), ran=sum(int(x[2]) - int(x[1]) - int(x[4]) for x in ended), waited=sum(int(x[1]) - int(x[0]) for x in ended))


WHO_HOURS = 6


def who_waited(now, done, waiting):
    """For each name, how long its jobs of the last hours stood in line and ran, longest wait first: who is held up, and by whom."""
    names = {}
    for record in [r for r in done if r["end"] and r["end"] > now - WHO_HOURS * 3600] + waiting:
        begun = record.get("start") or now
        waits, ran, left = names.setdefault(record["who"], ([], [], []))
        waits.append(max(0, begun - record["arrived"]))
        if record.get("end"):
            ran.append(record["end"] - begun)
        else:
            left.append(record)
    middle = lambda numbers: sorted(numbers)[len(numbers) // 2]
    rows = [dict(who=who, jobs=len(waits), line=len(left), waited=sum(waits), middle=middle(waits), most=max(waits), ran=sum(ran)) for who, (waits, ran, left) in names.items()]
    return sorted(rows, key=lambda row: -row["waited"])


def runs_seen():
    try:
        return json.loads(read(RUNS) or "{}")
    except ValueError:
        return {}


def note_runs():
    """Finds runs of tools/apps.py over many programs: no jobs themselves, they start jobs. They are known by their process, and what they say by where it writes to."""
    now, runs = time.time(), runs_seen()
    known = {key: run for key, run in runs.items() if now - run["seen"] < 86400}
    for pid in filter(str.isdigit, os.listdir("/proc")):
        args = read(f"/proc/{pid}/cmdline").split("\0")[:-1]
        at = next((i for i, a in enumerate(args[:3]) if os.path.basename(a) == "apps.py"), 0)
        if at and args[at + 1 : at + 2] == ["run"] and os.path.basename(args[0]).startswith("python3"):
            began, folder = born(pid)[0], link(f"/proc/{pid}/cwd")
            key = next((k for k, run in known.items() if run["id"] == "run" + pid and abs(run["start"] - began) < 5), f"{pid} {began:.0f}")
            known.setdefault(key, dict(id="run" + pid, file=link(f"/proc/{pid}/fd/1"), start=began, folder=folder, command=" ".join(args[at:]), name=given_name(pid)))
            # The same work, however many jobs do it: compiler and mode.
            compilers = [os.path.realpath(os.path.join(folder, a)) if "/" in a else a for a in args[at + 2 :]]
            known[key]["work"] = " ".join(a for i, a in enumerate(compilers) if a not in ("-j", "--keep", "--again") and compilers[i - 1] != "-j")
            known[key]["seen"] = now
    with noting:
        with open(RUNS + ".new", "w") as f:
            json.dump(known, f)
        os.replace(RUNS + ".new", RUNS)
    return known


noting = threading.Lock()


def begun_by(run, jobs):
    """Those jobs in line or at work that this run has started: what the page says of them."""
    found = []
    for j in jobs:
        if "run" + j.get("parent", "") == run["id"]:
            single = re.search(r"apps\.py one \S+ (\S+)", j["command"])
            said = re.findall(r"^== (?!done)(\S+)", read(f"{SAID}/{j['id']}.log")[-200000:], re.M)
            found.append(dict(id=j["id"], short=j["short"], arrived=j["arrived"], start=j.get("start", 0), on=single[1] if single else said[-1] if said else ""))
    return found


def many(jobs):
    """Those runs that are at work, and those that have ended, as finished jobs. `jobs`: all that wait or run."""
    now, alive, ended = time.time(), [], []
    runs = sorted(note_runs().values(), key=lambda run: run["start"])
    for i, run in enumerate(runs):
        text = read(run["file"]) if allowed(run["file"]) else ""
        total = re.search(r"^(\d+) of \d+ to do$", text, re.M)
        lines = [line for line in text[total.end() if total else 0 :].splitlines() if re.match(r"(ok|fails|out) +\S+ +\d|[\w+.-]+: \S", line)]
        counts = {}
        for line in lines:
            for what in [line.split()[0] if re.match("ok|fails|out", line) else "not compared", *re.findall(r"engine: (right|wrong|now and then|not tried|may be wrong)", line)]:
                what = "engine " + what if what in ("right", "wrong", "now and then", "not tried", "may be wrong") else what
                counts[what] = counts.get(what, 0) + 1
        done, of = len(lines), int(total[1]) if total else 0
        shown = dict(run, total=of, done=done, counts=counts, short=shorten(run["command"]), who=whose(run["name"], run["folder"], run["command"], ""), kind="many programs", cores=0, arrived=run["start"], cpu=0)
        if now - run["seen"] < 5:
            last = text.rstrip().rpartition("\n")[2]
            alive.append(dict(shown, jobs=begun_by(run, jobs), note=last[3:] if last.startswith("-- waits") else ""))
            continue
        later = next((other for other in runs[i + 1 :] if other["work"] == run["work"]), None)
        whole = total and done >= of
        said = [line[3:] for line in text.splitlines()[-3:] if line.startswith("-- ")]  # what somebody wrote who ended it, or the run itself
        how = f"all {of} done" if whole else ("failed" if "Traceback" in text[-3000:] else "stopped") + f" at {done} of {of}" + "".join(": " + line for line in said)
        wrote = os.path.getmtime(run["file"]) if os.path.isfile(run["file"]) else 0
        ended.append(dict(shown, end=max(run["seen"], wrote), code="0" if whole else "stopped", how=how, next=later["id"] if later else ""))
    return alive, ended


def allowed(file):
    """Only what lies in our own folders is shown."""
    return os.path.realpath(file).startswith((HOME + "/", os.path.realpath(DIR) + "/", "/scratch/"))


def output(name, since, inode):
    """What a job says, from byte `since` on, or its end if that is negative or the file is another one now."""
    if re.fullmatch(r"z?\d+\.\d+", name):
        file = f"{SAID}/{name}.log"
    else:
        file = next((run["file"] for run in runs_seen().values() if run["id"] == name), "")
    if not file or not allowed(file) or not os.path.isfile(file):
        return dict(text="", missing=True)
    with open(file, "rb") as f:
        what = os.fstat(f.fileno())
        first = since < 0 or since > what.st_size or inode != what.st_ino or what.st_size - since > 1 << 20
        since = max(0, what.st_size - END) if first else since
        f.seek(since)
        data = f.read(what.st_size - since)
    if first and since:  # not from the middle of a line
        data = data[data.find(b"\n") + 1 :]
    # A character may be only half there: the rest comes with the next answer.
    half = next((cut for cut in range(1, 4) if data[-cut:][:1] >= b"\xc0" and len(data) >= cut), 0)
    whole = data[: len(data) - half] if half and "\ufffd" in data[-half:].decode(errors="replace") else data
    return dict(text=whole.decode(errors="replace"), first=first, cut=first and since > 0, next=what.st_size - (len(data) - len(whole)), inode=what.st_ino, file=os.path.realpath(file), errors=os.path.exists(file[:-3] + "err"))


def expected(timing, done):
    """How long a timing may take: as the same command took before, or else its `timeout`; None if there is neither."""
    before = next((d["end"] - d["start"] for d in done if d["code"] == "0" and (d["command"], d["folder"]) == (timing["command"], timing["folder"])), None)
    limit = re.match(r"(?:\S*/)?timeout (?:-\S+ )*([\d.]+)([smhd]?) ", timing["command"])
    return before if before is not None else float(limit[1]) * {"m": 60, "h": 3600, "d": 86400}.get(limit[2], 1) if limit else None


def phase(now, running, timings, done):
    """What the machine is at: a title, and lines of text in which {"left": TIME} counts down to a time and {"since": TIME} up from it."""
    first, last = (int(n) for n in (read(DIR + "/timings.last").split() + ["0", "0"])[:2])
    at_work = next((r for r in running if r["kind"] == "timing alone"), None)
    later = []
    if first and now - first < ROW:
        # As `in_row` in tools/turn.py: a round has those that were in line when it began.
        later = [t for t in timings if int(t["arrived"]) > first] if at_work else []
        timings = [t for t in timings if t not in later]
    if at_work:
        if last or first > at_work["start"] + 2:
            first = at_work["start"]  # one of the older turn.sh, which does not note it
        before = sum(d["kind"] == "timing alone" and d["start"] >= first for d in done)
        lines = [[f"{before + 1} of {before + 1 + len(timings)}: {at_work['who']}, {at_work['short']}, for ", {"since": at_work["start"]}]]
        # The guess goes through those in line until the time for timings in a row is up.
        times = [expected(t, done) for t in [at_work] + timings]
        free = max(now, at_work["start"] + times[0]) if times[0] is not None and now < at_work["start"] + times[0] + 5 else None
        for time_needed in times[1:]:
            if free is not None and free < first + ROW:
                free = free + time_needed if time_needed is not None else None
        if timings:
            lines.append(["tests run again in ", {"left": first + ROW}, " at the latest, or when the benchmark that runs then has ended"])
        else:
            lines.append(["tests run again when it has ended"])
        if later:
            lines.append([f"{len(later)} more came later and wait{'s' * (len(later) == 1)} for the next round, 20 minutes after this one at the earliest"])
        return "Running benchmarks", lines + ([["probably in about ", {"left": free}, " (a guess, by earlier runs and time limits)"]] if free is not None else [])
    in_row = first and now - first < ROW and any(int(t["arrived"]) <= first for t in timings)
    away = os.path.exists(DIR + "/elsewhere") and now - os.path.getmtime(DIR + "/elsewhere") < 100
    never = os.path.exists(DIR + "/no-drain")
    in_row = in_row and not never
    came = [max(t["arrived"], last) for t in timings if (t["given"] or not away) and not never]  # the others stop nobody: see `timings` in tools/turn.py
    if timings and (in_row or came and min(came) + DRAIN <= now):
        lines = [[f"for {timings[0]['who']}, {timings[0]['short']}, which waits for ", {"since": timings[0]["arrived"]}]]
        if running:
            for pid, since in (x.split() for x in read(DIR + "/idle").splitlines()):
                still = next((r for r in running if r["id"].endswith("." + pid)), None)
                if still and now - os.path.getmtime(DIR + "/idle") < 60:
                    lines.append([{"bad": f"{still['who']}, {still['short'][:70]}, has used no processor time for "}, {"since": int(since)}, {"bad": "; after 5 minutes it is ended"}])
            lines.append([f"{len(running)} running job{'s' * (len(running) > 1)} must end first, {'only short ones start meanwhile' if not in_row and came and now - min(came) - DRAIN >= FILL else 'no other starts'}; the longest is {running[0]['who']}, {running[0]['short']}, for ", {"since": running[0]["start"]}])
        if timings[1:]:
            lines.append([f"then {len(timings) - 1} more: " + "; ".join(f"{t['who']}, {t['short']}" for t in timings[1:])])
        return "Draining for benchmarks", lines
    if timings and not came:
        wait = [f"{len(timings)} benchmark{'s wait' if len(timings) > 1 else ' waits'} until this machine is free by itself: " + ("they stop nobody here for now, by the file target/no-drain" if never else "simbox takes them now, so they stop nobody here")]
        return ("Running tests" if running else "Idle"), ([[f"{len(running)} job{'s' * (len(running) > 1)}"]] if running else []) + [wait]
    wait = [f"{len(timings)} benchmark{'s wait' if len(timings) > 1 else ' waits'}: draining for them begins in ", {"left": min(came) + DRAIN}, " at the latest, sooner if the machine gets free"] if timings else ["no benchmark is waiting"]
    return ("Running tests" if running else "Idle"), ([[f"{len(running)} job{'s' * (len(running) > 1)}"]] if running else []) + [wait]


@functools.lru_cache
def processor():
    name = re.search(r"model name\s*: (.*)", read("/proc/cpuinfo"))
    return re.sub(r" \d+-Core Processor", "", name[1]) if name else ""


measured = [0.0, 0.0, 0.0]  # time, processor time until then, cores at work since the time before


def at_work():
    """How many cores of the machine are at work."""
    ticks = [int(n) for n in read("/proc/stat").split("\n", 1)[0].split()[1:9]]
    now, busy = time.time(), (sum(ticks) - ticks[3] - ticks[4]) / os.sysconf("SC_CLK_TCK")
    if now - measured[0] > 1.5:
        measured[:] = now, busy, (busy - measured[1]) / (now - measured[0])
    return measured[2]


def state():
    now, alive = time.time(), scripts()
    started, done = logged()
    running, waiting, pausing, timings, waiting_pids = [], [], [], [], set()
    for folder, found in (("timings", timings), ("queue", waiting)):
        for ticket in sorted(os.listdir(f"{DIR}/{folder}")) if os.path.isdir(f"{DIR}/{folder}") else []:
            pid = ticket.rpartition(".")[2]
            waiting_pids.add(pid)
            if pid in alive:
                s = alive[pid]
                cores, *said = read(f"{DIR}/{folder}/{ticket}").split() or [""]
                given = "given" in said
                rank = "given to " + os.uname().nodename if given else "a round: one at a time has a place" if "round" in said else "later: one fuzzer at a time has a place" if "fuzz" in said else "later" if ticket.startswith("z") else "two of these at a time" if "waits" in said and "tests" in said else "goes first" if folder == "queue" and ticket.startswith("00") else ""
                found.append(job(s["kind"], s["folder"], s["command"], s["name"], ticket, cores, given=given, id=ticket, arrived=arrival(ticket), note=rank, pid=pid, parent=s["parent"]))
    for pid, s in alive.items():
        if pid in waiting_pids or not (holds(pid, "machine.lock") or has_cores(pid)):
            continue
        log = next((started.pop(t) for t in list(started) if t.endswith("." + pid)), None)
        if log:
            running.append(dict(log, parent=s["parent"]))
        elif s["kind"] == "quiet" and any(re.match(r"sleep \d+$", c) for c, _ in children(pid)):  # only the turn.sh from before 27 December 2026
            pausing.append(job(s["kind"], s["folder"], s["command"], s["name"], arrived=s["born"], note="lets others through, back within 2 minutes"))
        else:  # not in the log (begun before there was one): it runs since its child does
            start = min((b for _, b in children(pid)), default=s["born"])
            running.append(job(s["kind"], s["folder"], s["command"], s["name"], arrived=s["born"], start=start, parent=s["parent"]))
    running.sort(key=lambda r: r["start"])
    done += [dict(record, end=0, code="killed") for record in started.values()]  # kill -9 leaves no second line
    done.sort(key=lambda r: r["end"] or r["start"], reverse=True)
    title, lines = phase(now, running, timings, done)
    runs, ended = many(running + timings + waiting)
    whos, since = who_waited(now, done, timings + waiting), min((r["start"] for r in done), default=now)
    done = sorted(done[:40] + ended, key=lambda r: r["end"] or r["start"], reverse=True)
    old = pausing + [w for w in waiting if w["kind"] == "timing alone"]
    if old:  # begun with the turn.sh from before 27 December 2026
        lines[-1:] = ([] if lines[-1:] == [["no benchmark is waiting"]] else lines[-1:]) + [[f"{len(old)} benchmark{'s wait' if len(old) > 1 else ' waits'} by the old rule, which has no 20 minutes"]]
    memory = {k: int(v) / 1048576 for k, v in re.findall(r"(\w+):\s+(\d+) kB", read("/proc/meminfo"))}
    cores = os.cpu_count()
    used = sum(r["cores"] for r in running)
    first = next((w for w in waiting if w["cores"]), None)
    why = ""
    if title in ("Running tests", "Idle") and waiting + timings:
        if first and first["cores"] > cores - used:
            why = f"{used} cores are given out, the first in line asks for {first['cores']} more. More than {cores - cores * 8 // 32} are given out while no more than {max(cores * 26 // 32, cores - first['cores']) - cores * 8 // 32} are really at work (landings: {cores * 8 // 32} more); jobs of half a minute start at once. "
            why += "Others that fit go ahead until it has waited for 5 minutes." if now - first["arrived"] < FILL else f"All wait for that; the longest running is {running[0]['who']}, {running[0]['short'][:60]}." if running else ""
        elif running and memory["MemAvailable"] < 12:
            why = "Less than 12 GB of memory are free. Nothing new starts until there are."
    disks = {d: shutil.disk_usage(d).free / 2**30 for d in ("/scratch", "/home") if os.path.isdir(d)}
    return dict(now=now, host=os.uname().nodename, processor=processor(), many=runs, title=title, lines=lines, running=running, waiting=timings + waiting + pausing, why=why, cores=cores, used=used, asked=sum(w["cores"] or 0 for w in waiting), busy=at_work(),
                load=os.getloadavg()[0], free=memory["MemAvailable"], memory=memory["MemTotal"], disks=disks, welcome=os.path.exists(DIR + "/tests-welcome"), done=done, lane=lane(now), whos=whos, who_since=max(now - WHO_HOURS * 3600, since))


PAGE = """<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Queue</title><style>
:root { color-scheme: light dark; --dim: light-dark(#666, #999); --line: light-dark(#ddd, #333); --bad: light-dark(#b3261e, #ff8a80); --good: light-dark(#2e7d32, #81c784) }
body { font: 15px/1.45 system-ui, sans-serif; max-width: 1000px; margin: 0 auto; padding: 0 1em }
#all { position: sticky; top: 0; background: Canvas; padding: .6em 0; border-bottom: 1px solid var(--line); z-index: 1 } #all a { color: inherit; margin-right: 2em; display: inline-block; text-decoration: none } .machine { container-type: inline-size; scroll-margin-top: 3em; margin-top: 1em }
@media (min-width: 1400px) { body { max-width: 1900px } #machines { display: grid; grid-template-columns: 1fr 1fr; gap: 0 2.5em } }
 h1 { font-size: 2em; line-height: 1.2; margin: .2em 0 } .lines { font-size: 1.15em; margin-bottom: 1em; overflow-wrap: anywhere } .lines b { font-variant-numeric: tabular-nums } h2 { font-size: 1em; margin: 1.6em 0 .3em }
.dim, .job small { color: var(--dim) } .bad { color: var(--bad) } .why { font-weight: 600; margin: .3em 0 }
.job { display: grid; grid-template-columns: 11em 1fr 18em; gap: 0 1em; padding: .4em 0; border-top: 1px solid var(--line); cursor: pointer }
.job small { display: block } .job small.bad { color: var(--bad) } .job code { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap } .job.open code { white-space: pre-wrap; overflow-wrap: anywhere }
table { border-collapse: collapse; width: 100%; font-variant-numeric: tabular-nums } td, th { text-align: right; padding: .3em .6em; border-top: 1px solid var(--line); font-weight: 400 } th { color: var(--dim); border: 0 } td:first-child, th:first-child { text-align: left; padding-left: 0 } .scroll { overflow-x: auto }
.many .bar { height: 8px; border-radius: 4px; background: var(--line); overflow: hidden; margin: .3em 0; grid-column: 1 / 4 } .bar i { display: block; height: 100%; background: var(--good) }
dialog { width: min(1100px, 96vw); height: 92vh; max-width: none; max-height: none; box-sizing: border-box; border: 1px solid var(--line); border-radius: 8px; padding: 0 } dialog[open] { display: flex; flex-direction: column } dialog::backdrop { background: #0008 }
#top { padding: .7em 1em; border-bottom: 1px solid var(--line); overflow-wrap: anywhere } #top button { float: right; font: inherit; margin-left: 1em } #what { max-height: 6em; overflow: auto; font: 12px/1.4 ui-monospace, monospace; color: var(--dim) }
#info { padding: .5em 1em; border-bottom: 1px solid var(--line); font-size: 14px; max-height: 40%; overflow: auto } #info:empty { display: none } #info a { text-decoration: underline; cursor: pointer }
#text { outline: none; flex: 1; overflow: auto; margin: 0; padding: .7em 1em; font: 12px/1.45 ui-monospace, monospace; white-space: pre-wrap; overflow-wrap: anywhere }
.lane { font-size: 13px; margin-top: 1.2em; overflow-wrap: anywhere }
.time a { font-size: 13px; text-decoration: underline }
.time { text-align: right; font-variant-numeric: tabular-nums } @container (max-width: 700px) { .job { grid-template-columns: 1fr auto } .job code { grid-column: 1 / 3; grid-row: 2 } }
</style><div id="all"></div><div id="machines"></div>
<template id="new"><div class="host dim"></div><h1 class="title"></h1><div class="lines"></div><div class="state dim"></div><h2 class="m"></h2><div class="many"></div><h2 class="r"></h2><div class="running"></div><h2 class="w"></h2><div class="why"></div><div class="waiting"></div><div class="lane dim"></div><h2 class="s"></h2><div class="whos scroll"></div><h2>Last finished</h2><div class="done"></div></template>
<dialog id="one"><div id="top"><button onclick="$('one').close()">Close</button><b id="name"></b> <span id="how" class="dim"></span><div id="what"></div></div><div id="info"></div><pre id="text" tabindex="0"></pre></dialog><script>
const $ = id => document.getElementById(id)
const span = s => (s = Math.max(0, Math.round(s)), s < 60 ? s + " s" : s < 3600 ? Math.floor(s / 60) + " min " + s % 60 + " s" : Math.floor(s / 3600) + " h " + Math.floor(s % 3600 / 60) + " min")
function add(to, tag, text, cls) { const e = to.appendChild(document.createElement(tag)); e.textContent = text; if (cls) e.className = cls; return e }
const clock = t => (t = Math.max(0, Math.round(t)), (t >= 3600 ? Math.floor(t / 3600) + ":" + String(Math.floor(t % 3600 / 60)).padStart(2, "0") : Math.floor(t / 60)) + ":" + String(t % 60).padStart(2, "0"))
const at = t => new Date(t * 1000).toTimeString().slice(0, 5)
let leafAnswers = false
// One machine: its part of the page, and what the server there says every two seconds.
function machine(name, base) {
const box = $("machines").appendChild(document.createElement("section")); box.className = "machine"; box.id = name; box.append($("new").content.cloneNode(true))
const part = x => box.querySelector("." + x), link = add($("all"), "a", name); link.href = "#" + name
const me = { name, base, inform, doing, jobs: () => s ? [...s.many, ...s.running, ...s.waiting, ...s.done] : [] }
part("title").textContent = name
function tell() {
  if (name == "leaf") leafAnswers = !!s
  link.textContent = s ? `${name}: ${s.title}, ${s.busy.toFixed(0)} of ${s.cores} cores at work, ${s.running.length} running, ${s.waiting.length} waiting` : `${name}: no answer` }
function show(id, jobs, times) {
  const box = part(id); box.textContent = ""
  if (!jobs.length) add(box, "div", "nothing", "dim")
  for (const j of jobs) {
    const row = add(box, "div", "", "job")
    add(add(row, "div", j.who), "small", "on " + name + (j.kind ? ", " + j.kind : "") + (j.cores && j.kind != "timing alone" ? ", " + j.cores + (j.cores > 1 ? " cores" : " core") : "") + (j.note ? ", " + j.note : ""))
    if (name == "simbox" && !s.welcome && leafAnswers && ["busy", "build"].includes(j.kind) && id != "done") add(row.firstChild, "small", "tests belong on leaf", "bad")
    add(row, "code", j.short).title = j.command + "\\n" + j.folder
    const [big, small, bad] = times(j), t = add(row, "div", big, bad ? "time bad" : "time"); add(t, "small", small)
    row.onclick = () => { if (!String(getSelection())) look(j, me) }
    if (j.next) {
      const to = [...s.many, ...s.done].find(x => x.id == j.next)
      if (to) add(t, "a", "goes on as " + to.short).onclick = e => { e.stopPropagation(); look(to, me) }
    }
    if (id == "many" && j.total) add(add(row, "div", "", "bar"), "i", "").style.width = 100 * j.done / j.total + "%"
  }
}
let s = null, got
// The clock of that machine, which goes on between two answers.
const now = () => s.now + (performance.now() - got) / 1000
function head() {
  if (!s || String(getSelection())) return
  part("title").textContent = s.title; part("lines").textContent = ""
  for (const line of s.lines) {
    const row = add(part("lines"), "div", "")
    for (const p of line) typeof p == "string" ? row.append(p) : p.bad ? add(row, "span", p.bad, "bad") : add(row, "b", clock(p.left ? p.left - now() : now() - p.since))
  }
}
setInterval(head, 1000)
const waited = j => "waited " + span(j.start - j.arrived)
function draw() {
  part("host").textContent = "Queue of " + name + (s.processor ? ", " + s.processor : ""); head(); tell()
  part("state").textContent = `${s.busy.toFixed(0)} of ${s.cores} cores in use, ${s.used} given out, ${s.asked} more asked for by those in line, load ${s.load.toFixed(1)} (threads, also those that wait for a core), ${s.free.toFixed(0)} of ${s.memory.toFixed(0)} GB memory free, ` + Object.entries(s.disks).map(([d, g]) => `${d} ${g.toFixed(0)} GB free`).join(", ")
  part("r").textContent = `Running (${s.running.length})`; part("w").textContent = `Waiting (${s.waiting.length})`; part("why").textContent = s.why
  part("m").textContent = s.many.length ? "Runs over many programs" : ""
  show("many", s.many, j => [doing(j), `${j.done} of ${j.total || "?"} done` + (j.done ? ": " + Object.entries(j.counts).map(([k, n]) => n + " " + k).join(", ") : "") + (left(j) && ", " + left(j)) + ", begun at " + at(j.start)])
  if (!s.many.length) part("many").textContent = ""
  part("lane").textContent = ""
  if (s.lane.jobs.length + s.lane.count) add(part("lane"), "div", `Beside the line (dev): ${s.lane.jobs.length} now, ${s.lane.count} in the last 6 hours, ran ${span(s.lane.ran)} in all, waited ${span(s.lane.waited)}`)
  for (const j of s.lane.jobs) add(part("lane"), "div", `${j.who}: ${j.short.slice(0, 90)}, ${j.state}, ${span(j.seconds)}`).title = j.command
  part("s").textContent = "Who stood in line, since " + at(s.who_since)
  const table = document.createElement("table"), line = (cells, tag) => { const row = add(table, "tr", ""); cells.forEach(c => add(row, tag, c)) }
  line(["", "jobs", "waited in all", "middle", "longest", "ran in all"], "th")
  for (const w of s.whos) line([w.who, w.jobs + (w.line ? `, ${w.line} still in line` : ""), span(w.waited), span(w.middle), span(w.most), span(w.ran)], "td")
  part("whos").replaceChildren(table)
  show("running", s.running, j => ["runs " + span(s.now - j.start), waited(j)])
  show("waiting", s.waiting, j => ["waits " + span(s.now - j.arrived), ""])
  show("done", s.done, j => [j.end ? "ran " + span(j.end - j.start) : "end not known", (j.how ? j.how : j.code == "killed" ? "killed, " : j.code != "0" ? "exit code " + j.code + ", " : "") + (j.how ? "" : waited(j)) + (j.cpu ? ", used " + (j.cpu / Math.max(1, j.end - j.start)).toFixed(1) + " cores" : "") + (j.end ? ", ended " + new Date(j.end * 1000).toTimeString().slice(0, 5) : ""), j.code != "0"])
}
// What a run over many programs does now: its time is mostly spent in line.
function doing(j) {
  const work = j.jobs.filter(x => x.start), wait = j.jobs.filter(x => !x.start)
  if (j.note) return j.note
  if (work.length) return "at work on " + (work.map(x => x.on).filter(x => x).join(", ") || "its next program")
  return wait.length ? "waiting for the machine for " + span(s.now - Math.min(...wait.map(x => x.arrived))) : "getting ready"
}
function inform(id) {
  const j = s && s.many.find(x => x.id == id)
  const box = $("info"); box.textContent = ""
  if (!j || !j.jobs) return
  add(box, "div", `Runs programs of crates.io one after the other, in jobs of the queue: ${j.done} of ${j.total || "?"} done, ${doing(j)}. A line below for each program that is done.`)
  for (const x of j.jobs) {
    const row = add(box, "div", "")
    add(row, "a", "job " + x.id.split(".").pop()).onclick = () => { const to = [...s.running, ...s.waiting].find(y => y.id == x.id); if (to) look(to, me) }
    row.append(x.start ? ` runs since ${at(x.start)} (${span(s.now - x.start)})${x.on ? ", at " + x.on : ""}` : ` waits in line since ${at(x.arrived)} (${span(s.now - x.arrived)})`)
  }
}
const left = j => j.done >= 5 && j.done < j.total ? "about " + span((s.now - j.start) / j.done * (j.total - j.done)) + " more (a guess)" : ""
async function tick() {
  try { s = await (await fetch(base + "state", { signal: AbortSignal.timeout(8000) })).json(); got = performance.now(); if (location.hash && !$("one").open) { const j = me.jobs().find(x => x.id && "#" + name + "/" + x.id == location.hash); if (j) look(j, me) } if (!String(getSelection())) draw() }
  catch (e) { s = null; part("title").textContent = name + " does not answer"; part("lines").textContent = ""; for (const x of ["host", "state", "m", "many", "r", "running", "w", "why", "waiting", "done"]) part(x).textContent = ""; tell() }
  setTimeout(tick, 2000)
}
tick()
}
// The output of one job. It follows the end, unless one has scrolled up.
let seen, where, next, inode, failed
function look(j, machine) {
  seen = j; where = machine; next = inode = -1; $("text").textContent = ""; $("how").textContent = ""
  $("name").textContent = machine.name + ", " + j.who + ": " + j.short; $("what").textContent = j.command + "\\n" + j.folder; $("what").style.whiteSpace = "pre-wrap"
  history.replaceState(null, "", "#" + machine.name + "/" + (j.id || "")); delete $("text").dataset.empty; $("info").textContent = ""
  if (!$("one").open) $("one").showModal()
  $("text").focus(); follow()
}
async function follow() {
  const j = seen
  if (!$("one").open || !j) return
  where.inform(j.id)
  const now_ = where.jobs().find(x => x.id == j.id), ended = now_ && now_.code
  try {
    const o = j.id ? await (await fetch(`${where.base}output?id=${j.id}&since=${next}&inode=${inode}`, { signal: AbortSignal.timeout(8000) })).json() : { missing: true }
    if (j != seen) return
    if (o.missing) $("text").textContent = "nothing written so far"
    if (o.missing) $("how").textContent = now_ && now_.start ? "no output is kept: a benchmark, begun before there was this, or it goes to no file or pipe" : "waits in line"
    else {
      const t = $("text"), end = t.scrollHeight - t.scrollTop - t.clientHeight < 30, plain = o.text.replace(/\\x1b\\[[0-9;?]*[A-Za-z]|\\x1b\\][^\\x07]*\\x07/g, "").replace(/[^\\n]*\\r(?!\\n)/g, "")
      if (t.dataset.empty && plain) { t.textContent = ""; delete t.dataset.empty }
      if (o.first) t.textContent = (o.cut ? "...\\n" : "") + plain
      else if (plain) t.append(plain)
      if (!t.textContent) { t.textContent = "nothing written so far"; t.dataset.empty = 1 }
      if (t.textContent.length > 2e6) t.textContent = t.textContent.slice(-1e6)
      if (end || o.first) t.scrollTop = t.scrollHeight
      next = o.next; inode = o.inode
      $("how").textContent = (ended ? "has ended" + (now_.how ? ": " + now_.how : now_.code != "0" ? ", exit code " + now_.code : "") : now_ && now_.jobs ? where.doing(now_) : "runs")
    }
  } catch (e) { $("how").textContent = "no answer" }
  clearTimeout(failed); failed = setTimeout(follow, ended ? 5000 : 1000)
}
$("one").onclose = () => history.replaceState(null, "", " ")
$("one").onclick = e => { if (e.target == $("one")) $("one").close() }
MACHINES
</script></html>"""


def watch():
    """Also runs that begin and end while nobody looks at the page are noticed."""
    while True:
        try:
            note_runs()
        except OSError:
            pass
        for _ in range(2):
            if os.uname().nodename == "leaf" and not os.environ.get("DERUST_LOCKS"):
                try:  # as long as simbox answers, benchmarks do not stop the tests here: see `elsewhere` in tools/turn.py
                    socket.create_connection(("simbox", 22), 2).close()
                    with open(DIR + "/elsewhere", "w"):
                        pass
                except OSError:
                    pass
            time.sleep(30)


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        # A web page elsewhere that gives its own name this address may not read the queue.
        local = self.headers.get("Host", "").split(":")[0] in ("localhost", "127.0.0.1")
        path, _, query = self.path.partition("?")
        if not local or path not in ("/", "/state", "/output"):
            return self.send_error(404)
        if path == "/":
            # The page shows other machines, too: their servers are behind other ports of the same computer.
            calls = "".join(f'machine("{name}", "{base}")\n' for name, base in MACHINES)
            kind, body = "text/html", PAGE.replace("MACHINES\n", calls)
        elif path == "/state":
            kind, body = "application/json", json.dumps(state())
        else:
            asked = dict(urllib.parse.parse_qsl(query))
            number = lambda name: int(asked[name]) if re.fullmatch(r"-?\d{1,20}", asked.get(name, "")) else -1
            kind, body = "application/json", json.dumps(output(asked.get("id", ""), number("since"), number("inode")))
        self.send_response(200)
        self.send_header("Content-Type", kind + "; charset=utf-8")
        if re.fullmatch(r"http://(localhost|127\.0\.0\.1):\d+", self.headers.get("Origin", "")):  # the page of the other machine
            self.send_header("Access-Control-Allow-Origin", self.headers["Origin"])
        self.end_headers()
        self.wfile.write(body.encode())

    def log_message(self, *args):
        pass


# Name and where its server is: the first is this one. tools/queueview.sh opens the ways.
MACHINES = [("leaf", ""), ("simbox", "http://localhost:8124/")]

if __name__ == "__main__":
    threading.Thread(target=watch, daemon=True).start()
    http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1]) if len(sys.argv) > 1 else 8123), Handler).serve_forever()
