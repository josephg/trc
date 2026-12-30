#!/usr/bin/env python3
"""What declarations say, read by us and by rustc: signatures, fields, headers of impls and bounds, with their lifetimes.

    q test --build iter -- 'core/body/lab/declared.py $DERUST [FILE..]'

Without files: all programs of tests/run*. Lines of ours that rustc doesn't have, and the other way round, are printed for each file, and at the
end how many there are of each kind. Fails if there are more than KNOWN. `T: Sized` is left out: rustc adds it, and we ask for it otherwise."""
import collections, concurrent.futures, glob, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
# Most are associated types of a trait above another, whose lifetimes our rows of traits lose. The number may only fall.
KNOWN = 426
V, TRIPLE = "1.101.0", "x86_64-unknown-linux-gnu"


def lines(command):
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", env={**os.environ, "RUSTC_BOOTSTRAP": "1"}, timeout=120)
    found = [x for x in done.stdout.splitlines() if re.match(r"(unread )?(fn|type|impl|alias) \d", x) and " tr Sized(" not in x and " tr MetaSized(" not in x and " ROW " not in x]
    return collections.Counter(found), done, done.stdout.count(" ROW ")


def compare(ours, driver, path):
    main = f"{path}/main.rs" if os.path.isdir(path) else path
    text = open(main, errors="replace").read()
    edition = re.search(r"^// *edition: *(\d+)", text, re.M)
    how = ["--edition", edition[1] if edition else "2021", "-Awarnings"]
    a, done, rows = lines([ours, "-Z", "core=declared", *how, main, "-o", tempfile.mktemp()])
    b, *_ = lines([driver, *how, main])
    why = "" if done.returncode in (0, 1) else f"exit {done.returncode}: {done.stderr[-300:]}"
    return path, a, b, why, rows


def main():
    ours, *files = sys.argv[1:]
    ours = os.path.abspath(ours)
    os.chdir(f"{HERE}/../../..")
    dev = subprocess.run([f"{HERE}/rustc_dev.sh", V, TRIPLE], check=True, capture_output=True, text=True).stdout.strip()
    lib = subprocess.run(["rustc", f"+{V}", "--print", "sysroot"], check=True, capture_output=True, text=True).stdout.strip() + "/lib"
    driver = f"{tempfile.mkdtemp()}/declared"
    subprocess.run(["rustc", f"+{V}", "--edition", "2024", "--cap-lints=allow", f"{HERE}/declared/main.rs", "-o", driver, "-L", dev,
                    f"-Clink-arg=-L{lib}", f"-Clink-arg=-Wl,-rpath,{lib}"], check=True, env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
    files = files or sorted(x for x in glob.glob("tests/run*/*") if x.endswith(".rs") or os.path.exists(f"{x}/main.rs"))
    same = wrong = empty = rows = 0
    kinds = collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("CORES", 4))) as pool:
        for path, a, b, why, of_rows in pool.map(lambda x: compare(ours, driver, x), files):
            rows += of_rows
            same += sum((a & b).values())
            if why or not a and b:
                empty += 1
                print(f"nothing of ours: {path} {why}")
                continue
            for sign, some in ("+", a - b), ("-", b - a):
                for line in some:
                    wrong += 1
                    kinds[sign + " " + re.sub(r"\d+:\d+", "", line).split("(")[0][:40]] += 1
                    print(f"{sign} {path}: {line}")
    for kind, n in kinds.most_common(40):
        print(f"{n:6} {kind}")
    print(f"{same} lines as rustc, {wrong} not, {empty} files without any of ours")
    print(f"{rows} signatures of fns are not in our rows as in the text, as these are still made from the old reader's types")
    sys.exit(wrong + empty > KNOWN)


main()
