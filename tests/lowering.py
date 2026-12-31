#!/usr/bin/env python3
"""The new way of a body (core/src/lowering.rs) makes programs: those of tests/run* do what they do with rustc.

    tests/lowering.py DERUST [--update] [FILE..]

tests/lowering.txt has the counts: how many bodies the new way took, at least, and how many went to today's reader for which reason, at most; and the
programs that go wrong all the same, which have to become right. --update writes it anew. With files, it prints what it finds for them."""
import collections, concurrent.futures, glob, os, re, subprocess, sys, tempfile

os.environ.setdefault("DERUST_STRICT", "1")
HERE = os.path.dirname(os.path.abspath(__file__))
LIST = f"{HERE}/lowering.txt"
sys.path.append(f"{HERE}/../tools")
import scores


def counted(compiler, path, folder):
    """By reason, the bodies of one program."""
    main = f"{path}/main.rs" if os.path.isdir(path) else path
    text = open(main, errors="replace").read()
    edition = re.search(r"^// *edition: *(\d+)", text, re.M)
    flags = re.match(r"// flags: (.*)", text)
    command = [compiler, "-Z", "core=tell", "--edition", edition[1] if edition else "2021", *(flags[1].split() if flags else []), "-Awarnings",
               main, "-o", f"{folder}/{abs(hash(path))}"]
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", env={**os.environ, "RUSTC_BOOTSTRAP": "1"}, timeout=60)
    return collections.Counter({what: int(n) for n, what in re.findall(r"^core: (\d+) (.*)$", done.stderr, re.M)})


def main():
    compiler, *rest = sys.argv[1:]
    compiler = os.path.abspath(compiler)
    os.chdir(f"{HERE}/..")
    files = [x for x in rest if x != "--update"]
    host = re.search(r"host: (.*)", subprocess.run(["rustc", "-vV"], capture_output=True, text=True).stdout)[1]
    left_out = r"tests/run_(linux|freebsd)/" if "darwin" in host else r"tests/run_freebsd/"
    programs = files or [f for f in sorted(glob.glob("tests/run*/*.rs") + glob.glob("tests/spec_*/*.rs")) if not re.match(left_out, f) and "_err/" not in f]
    counts = collections.Counter()
    with tempfile.TemporaryDirectory() as folder:
        # The images of the library first, which a new compiler makes once: on a busy machine no program's time is enough for that.
        with open(f"{folder}/x.rs", "w") as f:
            f.write("fn main() {}")
        for options in ([], ["-O"]):
            subprocess.run([compiler, *options, f"{folder}/x.rs", "-o", f"{folder}/x"], check=True, timeout=900)
    jobs = os.environ.get("JOBS") or os.environ.get("CORES", "4")
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(int(jobs)) as pool:
        for some in pool.map(lambda path: counted(compiler, path, folder), programs):
            counts += some
    done = subprocess.run(["tests/target.sh", compiler, host, *programs], capture_output=True, text=True, errors="replace",
                          env={**os.environ, "JOBS": jobs})
    wrong = re.findall(r"^(?:FAIL|COMPILE-FAIL|MISSING|NO RESULT) [^\s:]+", done.stdout, re.M)
    said = [f"{what} = {n}" for what, n in sorted(counts.items())] + sorted(wrong)
    if files or "--update" in rest:
        print(done.stdout)
    if files:
        return print(*said, sep="\n")
    scores.tell(compiler, "own", int(re.search(rf"^{host}: (\d+) ok", done.stdout, re.M)[1]), len(programs))
    if "--update" in rest:
        open(LIST, "w").write("\n".join(said) + "\n")
    known = open(LIST).read().splitlines()
    before = {what: int(n) for what, n in (row.rsplit(" = ", 1) for row in known if " = " in row)}
    bad = [f"new: {row}" for row in wrong if row not in known]
    bad += [f"gone, take it out of the list: {row}" for row in known if " = " not in row and row not in wrong]
    if counts["taken"] < before.get("taken", 1):
        bad.append(f"fewer bodies taken: {counts['taken']}, not {before.get('taken')}")
    bad += [f"more {what}: {n}, not {before.get(what, 0)}" for what, n in counts.items() if what != "taken" and n > before.get(what, 0)]
    print(*bad, sep="\n")
    print(f"lowering: {counts['taken']} bodies of {len(programs)} programs taken, {len(wrong)} programs wrong, {len(bad)} not as listed")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
