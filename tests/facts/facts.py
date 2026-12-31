#!/usr/bin/env python3
"""What each expression of 11 crates is, by derust and by rustc: types, adjustments, callees, closures and what they capture.

    q test --cores 8 --build iter -- 'python3 tests/facts/facts.py $DERUST [CRATE..]'

Both compile the crates with cargo as they are; `-Z core=facts` and `driver.rs` print the same lines. A body is right if each line that rustc has
of it is among ours: so a wrong type or callee is found in a program that compiles and seems to run. What a macro has written has no place of its
own and is not looked at. Fails if a crate is not there, or if a body differs that `known.txt` does not name; `--write` writes that file.
`--show TEXT`: all that differs in bodies with this in their line of `known.txt`.
"""
import argparse, collections, functools, os, re, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [f"{HERE}/../../tools", HERE]
import cratetests
from driver import build, V

CRATES = "bstr hashbrown serde_json itertools time rayon clap_builder serde_core regex_automata syn tokio".split()
KNOWN = f"{HERE}/known.txt"
SHOWN = int(os.environ.get("SHOWN", 60))
WRAP = """#!/usr/bin/python3 -I
import os, sys
a = sys.argv[1:]
if any(x.startswith("--print") for x in a) or "-vV" in a or "___" in a: os.execvp(a[0], a)
name = a[a.index("--crate-name") + 1] if "--crate-name" in a else ""
command = [os.environ["DERUST"], *a[1:]]
if name in os.environ["FACTS"].split(",") and "--out-dir" in a:
    command += ["-Z", "core=facts"]
    os.dup2(os.open(f"{os.environ['FACTS_OUT']}/{name}", os.O_WRONLY | os.O_CREAT | os.O_TRUNC), 1)
os.execvp(command[0], command)
"""


def facts(side, wrapper, work, crates, more):
    """Compiles everything; the folder with a file for each crate."""
    out, project = f"{work}/{side}", f"{work}/{side}-project"
    os.makedirs(out)
    shutil.copytree(f"{HERE}/crates", project)
    environment = {"PATH": f"{cratetests.toolchain()}/bin:/usr/bin:/bin", "HOME": work, "TMPDIR": work, "CARGO_HOME": cratetests.CARGO_HOME, "RUSTC_BOOTSTRAP": "1",
                   "RUSTC_WRAPPER": wrapper, "FACTS": ",".join(crates), "FACTS_OUT": out, "CARGO_TARGET_DIR": f"{work}/{side}-target", **more}
    command = ["cargo", "build", "--lib", "--keep-going", "--offline", "-j", os.environ.get("CORES", "4")]
    readable = [cratetests.CARGO_HOME, cratetests.CACHE, HERE, os.path.dirname(more.get("DERUST", HERE)), os.path.realpath(f"{os.path.dirname(wrapper)}")]
    done = subprocess.run(cratetests.sandboxed(command, work, readable), cwd=project, env=environment, capture_output=True, text=True, errors="replace")
    if done.returncode:
        print(f"{side}: cargo ends with {done.returncode}\n" + "\n".join(re.findall(r"^error.*\n.*", done.stderr, re.M)[:12]))
    return out


def plain(line):
    """Lifetimes count for nothing, nor whether `&*x` of a shared reference is written: that depends on them."""
    line = re.sub(r"\b(r[psvl] ?[^,() ]*|rb \d+:\d+)(?=[,)])", "re", line)
    line = re.sub(r"\bcv ([0-9a-f]+)/\d+", r"cv \1", line)
    line = re.sub(r"\b(fnp \S+|d[tpa] \w+):\d+", r"\1", line)
    return re.sub(r"^(e \S+ \S+) DR(\S*) (ref 0)", lambda m: f"{m[1]} {m[2] or '-'} {m[3]}", line)


def short(text):
    return re.sub(r"/\S*/registry/src/[^/]*/[^/]*/", "", text)


@functools.cache
def source(file):
    return open(file, "rb").read()


def text_at(line):
    """What stands in the source where a line says it."""
    file, place = line.split(" ")[1:3]
    from_, _, to = place.partition("-")
    return source(file)[int(from_):int(to or int(from_) + 20)].decode(errors="replace")


def compare(name, ours, theirs):
    have = {plain(line) for line in ours}
    places = collections.defaultdict(list)
    for line in have:
        places[tuple(line.split(" ", 3)[:3])].append(line)
    right = total = left_out = 0
    wrong = []
    for body in re.split(r"^(?=body )", theirs, flags=re.M)[1:]:
        head, *lines = body.splitlines()
        if any(line.startswith("odd ") for line in lines):
            left_out += 1
            continue
        total += 1
        lacking = [line for line in map(plain, lines) if line not in have]
        # The name of a fn that is called is no expression with us, but part of the call.
        lacking = [line for line in lacking if not re.match(r"e \S+ \S+ - fnd ", line) or places[tuple(line.split(" ", 3)[:3])]]
        # The text of `panic!("..")` and the like is no expression with us.
        lacking = [line for line in lacking if not (line.startswith("e ") and line.endswith(" ref 0(re, p str)") and text_at(line).startswith('"'))]
        right += not lacking
        if lacking:
            wrong.append((head, [(line, places[tuple(line.split(" ", 3)[:3])]) for line in lacking]))
    return right, total, left_out, wrong


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("derust")
    parser.add_argument("crates", nargs="*")
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--show")
    args = parser.parse_args()
    derust, crates = args.derust, args.crates
    crates = crates or CRATES
    derust = os.path.abspath(derust)
    work = tempfile.mkdtemp()
    driver = build(f"{work}/driver")
    with open(f"{work}/wrap", "w") as f:
        f.write(WRAP)
    os.chmod(f"{work}/wrap", 0o755)
    theirs = facts("rustc", driver, work, crates, {"LD_LIBRARY_PATH": f"{cratetests.toolchain()}/lib"})
    subprocess.run([derust, "--make-std", "x86_64-unknown-linux-gnu"], capture_output=True)
    ours = facts("derust", f"{work}/wrap", work, crates, {"DERUST": derust, "DERUST_CACHE": cratetests.CACHE, "DERUST_STRICT": "1"})
    kinds, failed, all_right, all_bodies, shown, differing = collections.Counter(), False, 0, 0, 0, []
    known = set(open(KNOWN).read().splitlines()) if os.path.exists(KNOWN) else set()
    for name in crates:
        lacking = [side for side, folder in (("rustc", theirs), ("derust", ours)) if not os.path.exists(f"{folder}/{name}")]
        if lacking:
            print(f"{name}: NOT THERE from {' and '.join(lacking)}")
            failed = True
            continue
        read = lambda folder: open(f"{folder}/{name}", errors="replace").read()
        right, total, left_out, wrong = compare(name, read(ours).splitlines(), read(theirs))
        print(f"{name:16} {right:6} of {total:6} bodies right, {left_out} left out")
        all_right, all_bodies = all_right + right, all_bodies + total
        for head, lines in wrong:
            for line, found in lines:
                kinds[line[0], "nothing there" if not found else "another"] += 1
        for head, lines in wrong:
            title = f"{name} {short(head[5:])}"
            differing.append(title)
            if title in known and not (args.show and args.show in title):
                continue
            shown += 1
            if shown <= SHOWN:
                print(f"  {title}")
                for line, found in lines[: 100 if args.show else 3]:
                    print(f"    `{' '.join(text_at(line).split())[:100]}`\n    rustc {short(line)[:300]}\n    ours  {short(' | '.join(found))[:300] or 'nothing'}")
    print(f"{all_right} of {all_bodies} bodies right; lines that differ: {dict(kinds)}")
    shutil.rmtree(work, ignore_errors=True)
    new = [title for title in differing if title not in known]
    gone = [title for title in known if title.split(" ")[0] in crates and title not in differing]
    print(f"{len(new)} differ that known.txt does not name, {len(gone)} that it names are right now: python3 tests/facts/facts.py DERUST --write")
    if args.write:
        with open(KNOWN, "w") as f:
            f.writelines(f"{title}\n" for title in sorted(differing))
    sys.exit(failed or bool(new) and not args.write)


main()
