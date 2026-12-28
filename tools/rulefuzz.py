#!/usr/bin/env python3
"""rulefuzz.py --cc COMPILER [-n N] [-s SEED] [-j JOBS] [NAME ..] : small changes to the programs of tests/invariants, on both sides of each rule.

A program there is as small as it can be, so a change of one statement mostly changes the verdict or leaves it just as it was. Each gets one to three of:
a statement less, twice, later or earlier; `&` for `&mut` and back; a loop, a branch, a block or a closure around a statement; a use of a variable put in.
Those that we are known to answer otherwise (BUT) are left out, unless --all. Rustc judges N programs (4000), of which those with an error of another
kind are left out. Prints
  same       both accept it, or both reject it
  ACCEPTED   only rustc rejects it, with these codes, and we do not with -C borrowck=nll either
  polonius   the same, but -C borrowck=nll rejects it: accepted by decision
  REJECTED   only derust rejects it"""
import argparse, collections, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))
import borrowcheck
from rustversion import VERSION

OURS = {"E0373", "E0381", "E0382", "E0384", "E0499", "E0502", "E0503", "E0505", "E0506", "E0507", "E0509", "E0510", "E0515", "E0521", "E0594",
        "E0596", "E0597", "E0713", "E0716", "E0309", "E0310", "E0700"}
WORDS = ("lifetime may not live long enough", "captured variable cannot escape", "is not general enough")
BATCH = 60
FORMS = ("{ %s }", "loop { %s break; }", "if c2() { %s }", "(|| { %s })();", "for _ in 0..2 { %s }", "while c2() { %s }", "if c2() { %s return; }",
         "if !c2() { panic!() } %s", "match 1 { 1 if c2() => { %s } _ => {} }")
USES = ("use_(&%s);", "use_(&mut %s);", "use_(%s);", "drop(%s);", "let q=&%s;", "let q=&mut %s;", "let q=%s;", "use_(&%s); return;",
        "let q=||use_(&%s); q();", "if c2() { drop(%s); }", "let q; { q=&%s; } use_(q);")


def seeds(names, known):
    """Name, head and text of the programs, those for edition 2024 only. `known`: also those that we answer otherwise."""
    folder = os.path.join(ROOT, "tests", "invariants")
    for name in names or sorted(f[:-4] for f in os.listdir(folder) if f.endswith(".txt")):
        head, body = open(f"{folder}/{name}.txt").read().split("#end\n")
        head = "\n".join(line for line in head.split("\n") if line not in ("#head", "fn main() {}", "#![allow(warnings)]"))
        for line in body.split("\n"):
            answer, _, text = line.partition(": ")
            if "fn f" in text and (known or " BUT " not in answer) and not text.startswith("#") and "static mut" not in text:
                yield name, head, text


def statements(text):
    """The text before the body of the last `fn f`, its statements, and what follows them."""
    start = text.find("{", text.find(")", text.rfind("fn f"))) + 1
    deep, begin, found, i = 0, start, [], start
    while i < len(text) and not (deep == 0 and text[i] in ")]}"):
        c = text[i]
        deep += (c in "([{") - (c in ")]}")
        if deep == 0 and (c == ";" or c == "}" and re.match(r"\s*(let|if|while|loop|match|for|use_|drop|\*|\w+ ?=) ?", text[i + 1:])
                          and not re.match(r"\s*let ", text[begin:])):
            found.append(text[begin:i + 1])
            begin = i + 1
        i += 1
    if text[begin:i].strip():
        found.append(text[begin:i])
    return text[:start], found, text[i:]


def changed(rng, text):
    before, l, after = statements(text)
    for _ in range(rng.choice((1, 1, 1, 2, 2, 3))):
        if not l:
            break
        i = rng.randrange(len(l))
        whole = l[i].rstrip().endswith((";", "}"))
        names = re.findall(r"(?:let (?:mut )?|[(,] ?(?:mut )?)([a-z]\w?)(?=[=;:, )])", before[before.rfind("fn f"):] + "".join(l))
        what = rng.randrange(12)
        if what == 0:
            del l[i]
        elif what == 1 and i + 1 < len(l):
            l[i], l[i + 1] = l[i + 1], l[i]
        elif what == 2 and whole:
            l.insert(rng.randrange(i, len(l) + 1), l[i])
        elif what == 3:
            at = [m.start() for m in re.finditer(r"&(?!&|raw)", l[i])]
            if at:
                j = rng.choice(at)
                l[i] = l[i][:j] + ("&" + l[i][j + 5:] if l[i].startswith("&mut ", j) else "&mut " + l[i][j + 1:])
        elif what in (4, 5) and whole and not re.match(r"\s*let ", l[i]):
            l[i] = " " + rng.choice(FORMS) % l[i]
        elif names:
            l.insert(rng.randrange(len(l) + 1), " " + rng.choice(USES) % rng.choice(names))
    return before + "".join(l) + after


def errors(command, path):
    """Per line of the file the codes of its errors, and whether they are the borrow checker's; and errors without a line."""
    done = subprocess.run(["bash", "-c", 'ulimit -t 60; exec "$@"', "x", *command, path], capture_output=True, text=True, errors="replace",
                          stdin=subprocess.DEVNULL)
    found, other = collections.defaultdict(list), []
    for block in re.split(r"\n(?=error)", "\n" + done.stderr):
        m = re.match(r"\n?error(?:\[(E\d+)\])?: (.*)", block)
        if not m or "aborting due" in m[2] or "could not compile" in m[2]:
            continue
        line = re.search(r"--> \S*?:(\d+):", block)
        if line:
            found[int(line[1])].append((m[1] or m[2][:70], m[1] in OURS or any(w in m[2] for w in WORDS)))
        else:
            other.append(m[2])
    return found, other


def judge(cc, tmp, number, programs):
    """For each program that has no error of another kind: its number, the kind of answer, rustc's codes and ours."""
    path = f"{tmp}/{number}.rs"

    def write(left):
        lines, at = ["#![allow(warnings)]", "fn main() {}"], {}
        for i in left:
            at[len(lines) + 1] = i
            _, head, text = programs[i]
            lines.append(f"mod p{i} {{ {' '.join(head.split())} fn c2() -> bool {{ true }} {text} }}")
        open(path, "w").write("\n".join(lines) + "\n")
        return at

    left = list(range(len(programs)))
    rustc = ["rustc", "--edition=2024", "--emit=metadata", "-o", path + ".m"]
    # An error of another kind may hide what is said of the others.
    for _ in range(12):
        at = write(left)
        found, other = errors(rustc, path)
        if other:
            raise SystemExit(f"rustc judges nothing: {other[0]}")
        bad = {at[n] for n, l in found.items() if n in at and not all(mine for _, mine in l)}
        if not bad:
            break
        left = [i for i in left if i not in bad]
    else:
        return []
    said = [errors([cc, "--edition=2024", "-o", path + ".o", "-C", "borrowck=" + how], path) for how in ("yes", "nll")]
    result = [(0, "crash", "", text[:200]) for _, other in said for text in other]
    for n, i in at.items():
        ours = [lines[n] for lines, _ in said]
        theirs, default = (",".join(sorted(code for code, _ in l)) for l in (found[n], ours[0]))
        if any(not mine for l in ours for _, mine in l):
            kind = "other"
        elif bool(theirs) == bool(default):
            kind = "same"
        else:
            kind = "REJECTED" if default else "polonius" if ours[1] else "ACCEPTED"
        result.append((i, kind, theirs, default))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cc", required=True)
    parser.add_argument("-n", type=int, default=4000)
    parser.add_argument("-s", type=int, default=1)
    parser.add_argument("-j", type=int, default=4)
    parser.add_argument("--all", action="store_true")
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()
    borrowcheck.or_not_run()
    os.environ["RUSTUP_TOOLCHAIN"] = VERSION
    version = subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout
    if f" {VERSION} " not in version:
        raise SystemExit(f"needs rustc {VERSION}, not {version.strip()}")
    rng = random.Random(args.s)
    all_seeds = list(seeds(args.names, args.all))
    programs = []
    for _ in range(args.n):
        name, head, text = rng.choice(all_seeds)
        programs.append((name, head, changed(rng, text)))
    counts, told = collections.Counter(), set()
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(args.j) as pool:
        batches = [programs[i:i + BATCH] for i in range(0, args.n, BATCH)]
        for batch, result in zip(batches, pool.map(lambda x: judge(os.path.abspath(args.cc), tmp, *x), enumerate(batches))):
            for i, kind, theirs, ours in result:
                counts[kind] += 1
                name, _, text = batch[i]
                if kind in ("ACCEPTED", "REJECTED", "other", "crash") and (kind, text) not in told:
                    told.add((kind, text))
                    print(f"{kind} {name} {theirs}{' / ' if theirs and ours else ''}{ours}: {'' if kind == 'crash' else text}")
    print(f"{args.n} programs: {dict(counts)}")
    sys.exit(any(counts[kind] for kind in ("ACCEPTED", "REJECTED", "crash")) or not counts)


main()
