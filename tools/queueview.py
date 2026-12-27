#!/usr/bin/env python3
"""A page to watch the queue of the machine for tests (tools/turn.py): what runs, what waits and why, what is done.
Runs on that machine, for 127.0.0.1 alone; tools/queueview.sh starts it and opens the way to it. queueview.py [PORT]"""
import http.server, json, os, re, shutil, sys, time

DIR = os.environ.get("DERUST_LOCKS") or os.path.expanduser("~/src/derust/target")
# As in tools/turn.py: seconds until a timing that waits stops the others, and those that timings have in a row, and until short jobs start all the same.
DRAIN, ROW, FILL = (int(os.environ.get("QUIET_" + n) or d) for n, d in (("DRAINS", 1200), ("ROW", 2700), ("FILL", 300)))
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


def job(kind, folder, command, name="", ticket="", cores="", **more):
    build = re.search(r"\bcargo (\+\S+ )?build\b", command)
    label = "timing alone" if kind == "quiet" else "build" if build else "busy"
    return dict(kind=label, who=whose(name, folder, command, ticket), short=shorten(command), command=command, folder=folder, cores=int(cores) if cores.isdigit() else 0, **more)


def born(pid):
    """When a process began, and its parent."""
    stat = read(f"/proc/{pid}/stat").rpartition(")")[2].split()
    return (float(stat[19]) / os.sysconf("SC_CLK_TCK") + time.time() - float(read("/proc/uptime").split()[0]), stat[1]) if stat else (time.time(), "")


def scripts():
    """The processes that are turn.py for this queue: PID -> its kind, command, folder, the name it was given."""
    found = {}
    for pid in filter(str.isdigit, os.listdir("/proc")):
        args = read(f"/proc/{pid}/cmdline").split("\0")[:-1]
        at = next((i for i, a in enumerate(args[:3]) if os.path.basename(a) in ("busy", "quiet")), 0)
        if at and re.match(r"python3|bash", os.path.basename(args[0])):
            since, parent = born(pid)
            found[pid] = dict(kind=os.path.basename(args[at]), command=" ".join(args[at + 1:]), folder=link(f"/proc/{pid}/cwd"), parent=parent, born=since)
            # Only this one variable is taken from its environment.
            found[pid]["name"] = next((v[10:] for v in read(f"/proc/{pid}/environ").split("\0") if v.startswith("TURN_NAME=")), "")
    # Its own children look the same until they become another program.
    return {p: s for p, s in found.items() if s["command"] != found.get(s["parent"], {}).get("command")}


def holds(pid, name):
    """Has it that lock file open?"""
    try:
        return any(link(f"/proc/{pid}/fd/{f}") == f"{DIR}/{name}" for f in os.listdir(f"/proc/{pid}/fd"))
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
    for line in read(DIR + "/queue.log").splitlines()[-1000:]:
        part = line.split("\t")
        if len(part) in (8, 9, 10) and part[2].isdigit():
            ticket, kind, start, end, code, name, folder, command, cores, cpu = (part + ["", ""])[:10]
            record = job(kind, folder, command, name, ticket, cores, arrived=arrival(ticket), start=int(start), end=int(end or 0), code=code, cpu=int(cpu or 0))
            if end:
                started.pop(ticket, None)
                done.append(record)
            else:
                started[ticket] = record
    return started, done


def expected(timing, done):
    """How long a timing may take: as the same command took before, or else its `timeout`; None if there is neither."""
    before = next((d["end"] - d["start"] for d in done if d["code"] == "0" and (d["command"], d["folder"]) == (timing["command"], timing["folder"])), None)
    limit = re.match(r"(?:\S*/)?timeout (?:-\S+ )*([\d.]+)([smhd]?) ", timing["command"])
    return before if before is not None else float(limit[1]) * {"m": 60, "h": 3600, "d": 86400}.get(limit[2], 1) if limit else None


def phase(now, running, timings, done):
    """What the machine is at: a title, and lines of text in which {"left": TIME} counts down to a time and {"since": TIME} up from it."""
    first, last = (int(n) for n in (read(DIR + "/timings.last").split() + ["0", "0"])[:2])
    at_work = next((r for r in running if r["kind"] == "timing alone"), None)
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
        return "Running benchmarks", lines + ([["probably in about ", {"left": free}, " (a guess, by earlier runs and time limits)"]] if free is not None else [])
    came = [max(t["arrived"], last) for t in timings]
    in_row = first and now - first < ROW and any(not last or t["arrived"] < last + 1 for t in timings)
    if timings and (in_row or min(came) + DRAIN <= now):
        lines = [[f"for {timings[0]['who']}, {timings[0]['short']}, which waits for ", {"since": timings[0]["arrived"]}]]
        if running:
            lines.append([f"{len(running)} running job{'s' * (len(running) > 1)} must end first, {'only short ones start meanwhile' if not in_row and now - min(came) - DRAIN >= FILL else 'no other starts'}; the longest is {running[0]['who']}, {running[0]['short']}, for ", {"since": running[0]["start"]}])
        if timings[1:]:
            lines.append([f"then {len(timings) - 1} more: " + "; ".join(f"{t['who']}, {t['short']}" for t in timings[1:])])
        return "Draining for benchmarks", lines
    wait = [f"{len(timings)} benchmark{'s wait' if len(timings) > 1 else ' waits'}: draining for them begins in ", {"left": min(came) + DRAIN}, " at the latest, sooner if the machine gets free"] if timings else ["no benchmark is waiting"]
    return ("Running tests" if running else "Idle"), ([[f"{len(running)} job{'s' * (len(running) > 1)}"]] if running else []) + [wait]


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
                rank = "later" if ticket.startswith("z") else "first: lands on main" if folder == "queue" and ticket.startswith("00") else ""
                found.append(job(s["kind"], s["folder"], s["command"], s["name"], ticket, read(f"{DIR}/{folder}/{ticket}"), arrived=arrival(ticket), note=rank, pid=pid))
    for pid, s in alive.items():
        if pid in waiting_pids or not holds(pid, "machine.lock"):
            continue
        log = next((started.pop(t) for t in list(started) if t.endswith("." + pid)), None)
        if log:
            running.append(log)
        elif s["kind"] == "quiet" and any(re.match(r"sleep \d+$", c) for c, _ in children(pid)):  # only the turn.sh from before 27 December 2026
            pausing.append(job(s["kind"], s["folder"], s["command"], s["name"], arrived=s["born"], note="lets others through, back within 2 minutes"))
        else:  # not in the log (begun before there was one): it runs since its child does
            start = min((b for _, b in children(pid)), default=s["born"])
            running.append(job(s["kind"], s["folder"], s["command"], s["name"], arrived=s["born"], start=start))
    running.sort(key=lambda r: r["start"])
    done += [dict(record, end=0, code="killed") for record in started.values()]  # kill -9 leaves no second line
    done.sort(key=lambda r: r["end"] or r["start"], reverse=True)
    title, lines = phase(now, running, timings, done)
    old = pausing + [w for w in waiting if w["kind"] == "timing alone"]
    if old:  # begun with the turn.sh from before 27 December 2026
        lines[-1:] = ([] if lines[-1:] == [["no benchmark is waiting"]] else lines[-1:]) + [[f"{len(old)} benchmark{'s wait' if len(old) > 1 else ' waits'} by the old rule, which has no 20 minutes"]]
    memory = {k: int(v) / 1048576 for k, v in re.findall(r"(\w+):\s+(\d+) kB", read("/proc/meminfo"))}
    cores = os.cpu_count()
    used = min(cores, sum(r["cores"] for r in running))
    first = next((w for w in waiting if w["cores"]), None)
    why = ""
    if title in ("Running tests", "Idle") and waiting + timings:
        if running and timings and holds(timings[0]["pid"], "gate.lock"):
            why = "A benchmark holds new jobs back for a minute, in case the machine gets free."
        elif first and first["cores"] > cores - used:
            why = f"The first in line needs {first['cores']} cores, {cores - used} of {cores} are free. "
            why += "Others that fit go ahead until it has waited for 5 minutes." if now - first["arrived"] < FILL else f"All wait for that, and it for {running[0]['who']}, {running[0]['short'][:60]}." if running else ""
        elif running and memory["MemAvailable"] < 12:
            why = "Less than 12 GB of memory are free. Nothing new starts until there are."
    disks = {d: shutil.disk_usage(d).free / 2**30 for d in ("/scratch", "/home") if os.path.isdir(d)}
    return dict(now=now, host=os.uname().nodename, title=title, lines=lines, running=running, waiting=timings + waiting + pausing, why=why, cores=cores, used=used,
                load=os.getloadavg()[0], free=memory["MemAvailable"], memory=memory["MemTotal"], disks=disks, done=done[:30])


PAGE = """<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Queue</title><style>
:root { color-scheme: light dark; --dim: light-dark(#666, #999); --line: light-dark(#ddd, #333); --bad: light-dark(#b3261e, #ff8a80) }
body { font: 15px/1.45 system-ui, sans-serif; max-width: 1000px; margin: 1.2em auto; padding: 0 1em } h1 { font-size: 2em; line-height: 1.2; margin: .2em 0 } #lines { font-size: 1.15em; margin-bottom: 1em; overflow-wrap: anywhere } #lines b { font-variant-numeric: tabular-nums } h2 { font-size: 1em; margin: 1.6em 0 .3em }
.dim, .job small { color: var(--dim) } .bad { color: var(--bad) } #why { font-weight: 600; margin: .3em 0 }
.job { display: grid; grid-template-columns: 11em 1fr 15em; gap: 0 1em; padding: .4em 0; border-top: 1px solid var(--line); cursor: pointer }
.job small { display: block } .job code { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap } .job.open code { white-space: pre-wrap; overflow-wrap: anywhere }
.time { text-align: right; font-variant-numeric: tabular-nums } @media (max-width: 700px) { .job { grid-template-columns: 1fr auto } .job code { grid-column: 1 / 3; grid-row: 2 } }
</style><div id="host" class="dim">Queue</div><h1 id="title"></h1><div id="lines"></div><div id="machine" class="dim"></div><h2 id="r"></h2><div id="running"></div><h2 id="w"></h2><div id="why"></div><div id="waiting"></div>
<h2>Last finished</h2><div id="done"></div><script>
const $ = id => document.getElementById(id), open = new Set()
const span = s => (s = Math.max(0, Math.round(s)), s < 60 ? s + " s" : s < 3600 ? Math.floor(s / 60) + " min " + s % 60 + " s" : Math.floor(s / 3600) + " h " + Math.floor(s % 3600 / 60) + " min")
function add(to, tag, text, cls) { const e = to.appendChild(document.createElement(tag)); e.textContent = text; if (cls) e.className = cls; return e }
function show(id, jobs, times) {
  const box = $(id); box.textContent = ""
  if (!jobs.length) add(box, "div", "nothing", "dim")
  for (const j of jobs) {
    const key = id + j.arrived + j.command, row = add(box, "div", "", open.has(key) ? "job open" : "job")
    add(add(row, "div", j.who), "small", j.kind + (j.cores && j.kind != "timing alone" ? ", " + j.cores + (j.cores > 1 ? " cores" : " core") : "") + (j.note ? ", " + j.note : ""))
    const code = add(row, "code", open.has(key) ? j.command + "\\n" + j.folder : j.short); code.title = j.command + "\\n" + j.folder
    const [big, small, bad] = times(j), t = add(row, "div", big, bad ? "time bad" : "time"); add(t, "small", small)
    row.onclick = () => { if (String(getSelection())) return; open.has(key) ? open.delete(key) : open.add(key); draw() }
  }
}
let s, got
// The clock of that machine, which goes on between two answers.
const now = () => s.now + (performance.now() - got) / 1000
const clock = t => (t = Math.max(0, Math.round(t)), (t >= 3600 ? Math.floor(t / 3600) + ":" + String(Math.floor(t % 3600 / 60)).padStart(2, "0") : Math.floor(t / 60)) + ":" + String(t % 60).padStart(2, "0"))
function head() {
  if (!s || String(getSelection())) return
  $("title").textContent = s.title; $("lines").textContent = ""
  for (const line of s.lines) {
    const row = add($("lines"), "div", "")
    for (const p of line) typeof p == "string" ? row.append(p) : add(row, "b", clock(p.left ? p.left - now() : now() - p.since))
  }
}
setInterval(head, 1000)
const waited = j => "waited " + span(j.start - j.arrived)
function draw() {
  $("host").textContent = "Queue of " + s.host; document.title = s.title + " - " + s.host; head()
  $("machine").textContent = `${s.used} of ${s.cores} cores in use, load ${s.load.toFixed(1)}, ${s.free.toFixed(0)} of ${s.memory.toFixed(0)} GB memory free, ` + Object.entries(s.disks).map(([d, g]) => `${d} ${g.toFixed(0)} GB free`).join(", ")
  $("r").textContent = `Running (${s.running.length})`; $("w").textContent = `Waiting (${s.waiting.length})`; $("why").textContent = s.why
  show("running", s.running, j => ["runs " + span(s.now - j.start), waited(j)])
  show("waiting", s.waiting, j => ["waits " + span(s.now - j.arrived), ""])
  show("done", s.done, j => [j.end ? "ran " + span(j.end - j.start) : "end not known", (j.code == "killed" ? "killed, " : j.code != "0" ? "exit code " + j.code + ", " : "") + waited(j) + (j.cpu ? ", used " + (j.cpu / Math.max(1, j.end - j.start)).toFixed(1) + " cores" : "") + (j.end ? ", ended " + new Date(j.end * 1000).toTimeString().slice(0, 5) : ""), j.code != "0"])
}
async function tick() {
  try { s = await (await fetch("state", { signal: AbortSignal.timeout(8000) })).json(); got = performance.now(); if (!String(getSelection())) draw() }
  catch (e) { s = null; $("title").textContent = "No connection"; $("lines").textContent = ""; $("machine").textContent = "No answer. Is the tunnel open? tools/queueview.sh opens it again." }
  setTimeout(tick, 2000)
}
tick()
</script></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        # A web page elsewhere that gives its own name this address may not read the queue.
        local = self.headers.get("Host", "").split(":")[0] in ("localhost", "127.0.0.1")
        if not local or self.path not in ("/", "/state"):
            return self.send_error(404)
        kind, body = ("text/html", PAGE) if self.path == "/" else ("application/json", json.dumps(state()))
        self.send_response(200)
        self.send_header("Content-Type", kind + "; charset=utf-8")
        self.end_headers()
        self.wfile.write(body.encode())

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1]) if len(sys.argv) > 1 else 8123), Handler).serve_forever()
