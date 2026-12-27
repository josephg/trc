#!/usr/bin/env python3
"""A page to watch the queue of the machine for tests (tools/turn.sh): what runs, what waits and why, what is done.
Runs on that machine, for 127.0.0.1 alone; tools/queueview.sh starts it and opens the way to it. queueview.py [PORT]"""
import http.server, json, os, re, shutil, sys, time

DIR = os.environ.get("DERUST_LOCKS") or os.path.expanduser("~/src/derust/target")
NAMES = [("engine", r"engine-work|derust-engine"), ("opt", r"o3|opt"), ("optimiser and fuzzers", r"bugs|apps"), ("borrow checker", r"bck.*|borrow.*"),
         ("messages", r"json1.*|upstream"), ("threads", r"threads"), ("idiom", r"idiom"), ("landing and hourly run", r"quick|next.*|builds")]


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


def whose(name, folder, command):
    """Whose job it is: the name it was given, or a guess from its folder, then from the paths in its command."""
    if name:
        return name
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


def job(kind, folder, command, name="", **more):
    build = re.search(r"\bcargo (\+\S+ )?build\b", command)
    label = "timing alone" if kind == "quiet" else "build" if build else "busy"
    return dict(kind=label, who=whose(name, folder, command), short=shorten(command), command=command, folder=folder, **more)


def born(pid):
    """When a process began, and its parent."""
    stat = read(f"/proc/{pid}/stat").rpartition(")")[2].split()
    return (float(stat[19]) / os.sysconf("SC_CLK_TCK") + time.time() - float(read("/proc/uptime").split()[0]), stat[1]) if stat else (time.time(), "")


def scripts():
    """The processes that are turn.sh for this queue: PID -> its kind, command, folder, the name it was given."""
    found = {}
    for pid in filter(str.isdigit, os.listdir("/proc")):
        args = read(f"/proc/{pid}/cmdline").split("\0")[:-1]
        if len(args) > 2 and args[0].endswith("/bash") and re.search(r"(^|/)(busy|quiet)$", args[1]):
            since, parent = born(pid)
            found[pid] = dict(kind=os.path.basename(args[1]), command=" ".join(args[2:]), folder=link(f"/proc/{pid}/cwd"), parent=parent, born=since)
            # Only this one variable is taken from its environment.
            found[pid]["name"] = next((v[10:] for v in read(f"/proc/{pid}/environ").split("\0") if v.startswith("TURN_NAME=")), "")
    # Bash's own children for $(..) look the same for a moment.
    return {p: s for p, s in found.items() if s["command"] != found.get(s["parent"], {}).get("command")}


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
        if len(part) == 8 and part[2].isdigit():
            ticket, kind, start, end, code, name, folder, command = part
            record = job(kind, folder, command, name, arrived=arrival(ticket), start=int(start), end=int(end or 0), code=code)
            if end:
                started.pop(ticket, None)
                done.append(record)
            else:
                started[ticket] = record
    return started, done


def state():
    now, alive = time.time(), scripts()
    tickets = sorted(os.listdir(DIR + "/queue"))
    waiting_pids = {t.rpartition(".")[2] for t in tickets}
    started, done = logged()
    running, waiting, pausing = [], [], []
    for ticket in tickets:
        s = alive.get(ticket.rpartition(".")[2])
        if s:
            rank = "first: lands on main" if ticket.startswith("00") else "later" if ticket.startswith("z") else ""
            waiting.append(job(s["kind"], s["folder"], s["command"], s["name"], arrived=arrival(ticket), note=rank, pid=ticket.rpartition(".")[2]))
    for pid, s in alive.items():
        if pid in waiting_pids or link(f"/proc/{pid}/fd/9") != DIR + "/machine.lock":
            continue
        log = next((started.pop(t) for t in list(started) if t.endswith("." + pid)), None)
        if log:
            running.append(log)
        elif s["kind"] == "quiet" and any(re.match(r"sleep \d+$", c) for c, _ in children(pid)):
            pausing.append(job(s["kind"], s["folder"], s["command"], s["name"], arrived=s["born"], note="lets others through, back within 2 minutes"))
        else:  # not in the log (begun before there was one): it runs since its child does
            start = min((b for _, b in children(pid)), default=s["born"])
            running.append(job(s["kind"], s["folder"], s["command"], s["name"], arrived=s["born"], start=start))
    done += [dict(record, end=0, code="killed") for record in started.values()]  # kill -9 leaves no second line
    memory = {k: int(v) / 1048576 for k, v in re.findall(r"(\w+):\s+(\d+) kB", read("/proc/meminfo"))}
    places = int(read(DIR + "/places").strip() or 3)
    used = sum(r["kind"] != "timing alone" for r in running)
    why = ""
    if waiting:
        gate = waiting[0]["kind"] == "timing alone" and link(f"/proc/{waiting[0]['pid']}/fd/8") == DIR + "/gate.lock"
        if used < len(running):
            why = "A timing has the machine to itself. The others wait until it ends."
        elif gate and used:
            why = f"A timing waits for {used} job{'s' * (used > 1)} to end. Nothing new starts meanwhile."
        elif used >= places:
            why = f"All {places} places are taken."
        elif places > 3 and memory["MemAvailable"] < 12:
            why = "Less than 12 GB of memory are free. Nothing new starts until there are."
    disks = {d: shutil.disk_usage(d).free / 2**30 for d in ("/scratch", "/home") if os.path.isdir(d)}
    return dict(now=now, host=os.uname().nodename, running=sorted(running, key=lambda r: r["start"]), waiting=waiting + pausing, why=why, places=places, used=used,
                load=os.getloadavg()[0], cores=os.cpu_count(), free=memory["MemAvailable"], memory=memory["MemTotal"], disks=disks,
                done=sorted(done, key=lambda r: r["end"] or r["start"], reverse=True)[:30])


PAGE = """<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Queue</title><style>
:root { color-scheme: light dark; --dim: light-dark(#666, #999); --line: light-dark(#ddd, #333); --bad: light-dark(#b3261e, #ff8a80) }
body { font: 15px/1.45 system-ui, sans-serif; max-width: 1000px; margin: 1.2em auto; padding: 0 1em } h1 { font-size: 1.3em; margin: 0 } h2 { font-size: 1em; margin: 1.6em 0 .3em }
.dim, .job small { color: var(--dim) } .bad { color: var(--bad) } #why { font-weight: 600; margin: .3em 0 }
.job { display: grid; grid-template-columns: 11em 1fr 15em; gap: 0 1em; padding: .4em 0; border-top: 1px solid var(--line); cursor: pointer }
.job small { display: block } .job code { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap } .job.open code { white-space: pre-wrap; overflow-wrap: anywhere }
.time { text-align: right; font-variant-numeric: tabular-nums } @media (max-width: 700px) { .job { grid-template-columns: 1fr auto } .job code { grid-column: 1 / 3; grid-row: 2 } }
</style><h1 id="title">Queue</h1><div id="machine" class="dim"></div><h2 id="r"></h2><div id="running"></div><h2 id="w"></h2><div id="why"></div><div id="waiting"></div>
<h2>Last finished</h2><div id="done"></div><script>
const $ = id => document.getElementById(id), open = new Set()
const span = s => (s = Math.max(0, Math.round(s)), s < 60 ? s + " s" : s < 3600 ? Math.floor(s / 60) + " min " + s % 60 + " s" : Math.floor(s / 3600) + " h " + Math.floor(s % 3600 / 60) + " min")
function add(to, tag, text, cls) { const e = to.appendChild(document.createElement(tag)); e.textContent = text; if (cls) e.className = cls; return e }
function show(id, jobs, times) {
  const box = $(id); box.textContent = ""
  if (!jobs.length) add(box, "div", "nothing", "dim")
  for (const j of jobs) {
    const key = id + j.arrived + j.command, row = add(box, "div", "", open.has(key) ? "job open" : "job")
    add(add(row, "div", j.who), "small", j.kind + (j.note ? ", " + j.note : ""))
    const code = add(row, "code", open.has(key) ? j.command + "\\n" + j.folder : j.short); code.title = j.command + "\\n" + j.folder
    const [big, small, bad] = times(j), t = add(row, "div", big, bad ? "time bad" : "time"); add(t, "small", small)
    row.onclick = () => { if (String(getSelection())) return; open.has(key) ? open.delete(key) : open.add(key); draw() }
  }
}
let s
const waited = j => "waited " + span(j.start - j.arrived)
function draw() {
  $("title").textContent = document.title = "Queue of " + s.host
  $("machine").textContent = `${s.used} of ${s.places} places used, load ${s.load.toFixed(1)} on ${s.cores} threads, ${s.free.toFixed(0)} of ${s.memory.toFixed(0)} GB memory free, ` + Object.entries(s.disks).map(([d, g]) => `${d} ${g.toFixed(0)} GB free`).join(", ")
  $("r").textContent = `Running (${s.running.length})`; $("w").textContent = `Waiting (${s.waiting.length})`; $("why").textContent = s.why
  show("running", s.running, j => ["runs " + span(s.now - j.start), waited(j)])
  show("waiting", s.waiting, j => ["waits " + span(s.now - j.arrived), ""])
  show("done", s.done, j => [j.end ? "ran " + span(j.end - j.start) : "end not known", (j.code == "killed" ? "killed, " : j.code != "0" ? "exit code " + j.code + ", " : "") + waited(j) + (j.end ? ", ended " + new Date(j.end * 1000).toTimeString().slice(0, 5) : ""), j.code != "0"])
}
async function tick() {
  try { s = await (await fetch("state", { signal: AbortSignal.timeout(8000) })).json(); if (!String(getSelection())) draw() }
  catch (e) { $("machine").textContent = "No answer. Is the tunnel open? tools/queueview.sh opens it again." }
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
