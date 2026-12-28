#!/usr/bin/env python3
"""All programs of the trial through core/body, with rustc as the judge. On leaf, with $DERUST a compiler of this tree:
    all.py [SET..]      the sets are due, lab, std, mixed, drop, box, temp, unwind; without a name all
judge.sh calls it through the queue, for any commit of core/body. For each set: how many programs are valid, how many are wrong, how many
bodies came from core/body, the least number of them, and why today's reader had to take the others.
It fails if a program is wrong without a reason that has a name (KNOWN in cases.py), or if fewer bodies than LEAST were new: a check that
passes when all bodies go to the old reader is no check. When more is read, raise LEAST."""
import json, os, subprocess, sys, time
H = os.path.dirname(os.path.abspath(__file__))
SETS = {  # least number of new bodies, script, arguments, environment, what it is
    "due": (240, "cases.py", ["due/*.rs"], {"STEP": "1"}, "small programs about drops, with a panic at every place in turn"),
    "lab": (9880, "cases.py", [], {}, "the 725 programs of the body lab"),
    "std": (127, "std/run.py", [], {}, "std, println!, floats, 128 bits, raw pointers, constants"),
    "mixed": (92, "mixed.py", [], {}, "128 bits where a crate has other checks for overflow than the program"),
    "drop": (7050, "fuzz.py", ["drop", "150"], {}, "dropfuzz.py"),
    "box": (3450, "fuzz.py", ["box", "64"], {}, "dropfuzz.py with boxes, Vec and dyn"),
    "temp": (3140, "fuzz.py", ["temp", "100"], {}, "tempfuzz.py"),
    "unwind": (2700, "fuzz.py", ["unwind", "60"], {}, "dropfuzz.py --unwind: a panic at many places in turn"),
}
names = sys.argv[1:] or list(SETS); failed = []; table = []; begin = time.time()
if set(names) - set(SETS): sys.exit(__doc__)
for name in names:
    least, script, args, env, what = SETS[name]; at = time.time()
    r = subprocess.run([sys.executable, f"{H}/{script}", *args], env={**os.environ, **env, "LEAST": str(least)}, capture_output=True, text=True, errors="replace")
    line = next((l for l in r.stdout.splitlines() if l.startswith("SUM ")), None)
    if not line: failed.append(name); print(f"{name}: no result\n{r.stdout[-1500:]}\n{r.stderr[-3000:]}", flush=True); continue
    s = json.loads(line[4:]); ok = r.returncode == 0; failed += [] if ok else [name]
    table.append(f"{name:7} {s['valid']:5} {s['wrong']:5} {s['known']:5}   {s['new']:5} of {s['new'] + s['old']:<5} {least:6}  {time.time() - at:4.0f} s  {'' if ok else 'FAILED  '}{', '.join(f'{k} {n}' for k, n in s['why'][:6])}")
    print(f"== {name}: {what}\n" + "\n".join(l[:1500] for l in r.stdout.splitlines() if s["wrong"] and l.startswith("   ") and "missing" not in l and " old:" not in l), flush=True)
print("\nset     valid wrong named   bodies new     least   time  why the others went to today's reader"); print("\n".join(table))
print(f"\nin all {time.time() - begin:.0f} s; " + (f"FAILED: {' '.join(failed)}" if failed else "all right")); sys.exit(len(failed))
