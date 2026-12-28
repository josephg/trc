"""std/wide.rs where a crate has other checks for overflow than the program: then whoever makes the code of a body says whether it has them.
Against rustc, both ways round. LEAST as in cases.py."""
import collections, json, os, glob, tempfile, sys, world
from world import run
D = os.environ["DERUST"]; H = os.path.dirname(os.path.abspath(__file__)); T = tempfile.mkdtemp(); bad = took = miss = n = 0; WHY = []
W = world.World(T, f"{H}/cases/lab.rs"); f = f"{T}/wide.rs"; open(f, "w").write("extern crate lab;\n" + open(f"{H}/std/wide.rs").read())
at, why = W.of(f)
if not at: sys.exit("no world: " + why)
for lib, own in (["-O"], []), ([], ["-O"]):
    d = f"{T}/{len(lib)}"; os.makedirs(d); common = ["--edition", "2024", "--crate-type", "lib", "--crate-name", "lab", f"{H}/cases/lab.rs", "--out-dir"]
    for c in ["rustc", "+1.101.0", *lib, *common, d + "/r"], [D, "-j1", *lib, *common, d + "/d"]:
        r = run(c)
        if r[0]: sys.exit("lab.rs: " + r[2][-900:])
    r = run(["rustc", "+1.101.0", *own, "--edition=2024", "-Awarnings", "--extern", f"lab={d}/r/liblab.rlib", f, "-o", d + "/a"])
    if r[0]: sys.exit("rustc: " + r[2][-900:])
    c = run([D, "-j1", *own, "--edition", "2024", "--extern", f"lab={d}/d/liblab.rlib", f, "-o", d + "/b"], {"SLICE": at, "VERIFY": "1"}); n += 1
    l = [x for x in c[2].splitlines() if x.startswith("SLICE")]
    took += sum("took" in x for x in l); miss += sum("missing" in x for x in l); WHY += [x.split(": ", 1)[1][:90] for x in l if "missing" in x]
    if c[0]: bad += 1; print("   BUILD", own, c[2][-900:]); continue
    a, b = run([d + "/a"]), run([d + "/b"])
    if a[:2] != b[:2]:
        bad += 1; x, y = a[1].splitlines(), b[1].splitlines(); print("   DIFFERS", own, a[0], b[0], b[2][-300:], [p for p in zip(x, y) if p[0] != p[1]][:5])
print("SUM", json.dumps(dict(valid=n, wrong=bad, known=0, new=took, old=miss, why=collections.Counter(WHY).most_common())))
sys.exit(bad > 0 or took < int(os.environ.get("LEAST", 0)))
