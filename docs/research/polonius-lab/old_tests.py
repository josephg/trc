#!/usr/bin/python3
"""old_tests.py TESTS OUT : all of tests/ui of 1.100.1 (TESTS) with -Zpolonius=off by the rustc in the environment. OUT gets the errors about loans and lifetimes of each test and revision.
old_tests.py --differ OLD NEW : the tests for which two such files differ.
Tests that need other crates are left out, as are flags that this rustc does not know."""
import concurrent.futures, json, os, re, subprocess, sys, tempfile

LOANS = {"E0499", "E0502", "E0505", "E0506", "E0503", "E0597", "E0716", "E0713", "E0515", "E0510", "E0524", "E0500", "E0501", "E0373", "E0521", "E0621", "E0626", "E0700"}
LIFETIME = "lifetime may not live long enough"
HEADER = re.compile(r"^\s*//@\s*(?:\[([\w,-]+)\])?\s*([\w-]+)\s*:?\s*(.*)$", re.M)


def runs(path):
    """Revision and flags of each run of a test; nothing where it needs another crate."""
    said = HEADER.findall(open(path, errors="replace").read())
    if any(key.startswith(("aux-", "proc-macro")) for _, key, _ in said):
        return
    names = [n for _, key, value in said if key == "revisions" for n in value.split()] or [""]
    for name in names:
        flags = ["--cfg", name.replace("-", "_")] if name else []
        for of, key, value in said:
            if of and name not in of.split(","):
                continue
            if key == "compile-flags":
                flags += [f for f in value.split() if "polonius" not in f]
            elif key == "edition":
                flags.append(f"--edition={value.split()[0].split('..')[0] or 2015}")
        yield name, flags


def errors(path, flags):
    with tempfile.TemporaryDirectory() as folder:
        cmd = ["rustc", path, "--emit=metadata", "--cap-lints=allow", "--error-format=json", "-Zpolonius=off", *flags, "-o", f"{folder}/x"]
        try:
            run = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=60, cwd=folder, env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
        except subprocess.TimeoutExpired:
            return ["timeout"]
    found = []
    for line in run.stderr.splitlines():
        said = json.loads(line) if line.startswith('{"$message_type":"diagnostic"') else {"level": ""}
        if said["level"] != "error":
            continue
        code = said["code"]["code"] if said["code"] else ""
        if code in LOANS or said["message"] == LIFETIME:
            found += [f"{s['line_start']} {code or LIFETIME}" for s in said["spans"] if s["is_primary"]][:1]
        elif not said["message"].startswith("aborting"):
            found.append(f"other {code}")
    return sorted(found)


def make(tests, out):
    files = sorted(os.path.join(top, f) for top, _, names in os.walk(tests) for f in names if f.endswith(".rs") and "auxiliary" not in top)
    jobs = [(p, name, flags) for p in files for name, flags in runs(p)]
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        rows = pool.map(lambda j: errors(j[0], j[2]), jobs)
        said = {f"{os.path.relpath(p, tests)}#{name}": row for (p, name, _), row in zip(jobs, rows)}
    with open(out, "w") as f:
        json.dump(said, f, indent=0)
    print(len(said), "runs,", sum(any(not e.startswith("other") for e in r) for r in said.values()), "with errors about loans or lifetimes")


def differ(old, new):
    old, new = (json.load(open(f)) for f in [old, new])
    loans = lambda row: [e for e in row if not e.startswith("other")]
    others = lambda row: any(e.startswith("other") for e in row)
    count = 0
    for test in sorted(old.keys() & new.keys()):
        if loans(old[test]) != loans(new[test]):
            count += 1
            why = " (other errors differ too)" if others(old[test]) != others(new[test]) else ""
            print(f"{test}: old {loans(old[test])} new {loans(new[test])}{why}")
    print(len(old.keys() & new.keys()), "runs in both,", count, "differ")


if sys.argv[1] == "--differ":
    differ(*sys.argv[2:])
else:
    make(*map(os.path.abspath, sys.argv[1:]))
