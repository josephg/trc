#!/usr/bin/env python3
"""mutfuzz.py CC PROGRAM.. [-n N] [-s SEED] [-j JOBS] [--rustc RUSTC] [--keep DIR]: breaks valid programs in small ways, as a
programmer does: a `mut`, a `&` or a line is gone, a name, a type or an operator is another one. Prints what rustc rejects and we
accept (MISSED), and the other way round (ALARM). What only a borrow checker finds is left out.
Each case is one change of one program, made from its seed alone: `-n 1 -s SEED` makes it again, `--keep` keeps the programs."""
import argparse
import os
import random
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow

TOKEN = re.compile(
    r"""//[^\n]*|/\*.*?\*/|b?r(\#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?'(?:\\.[^']*|[^'\\])'|'\w+|\d[\w]*(?:\.\d[\w]*)?|\w+|=>|->|::|\.\.=|&&|\|\||[=!<>+\-*/]=|\s+|.""",
    re.S,
)
INTS = "u8 u16 u32 u64 usize i8 i16 i32 i64 isize".split()
TYPES = INTS + "bool char f64 String str".split()
OPERATORS = "+ - * / == != < > <= >= && ||".split()
REMOVABLE = "mut & * ? pub ref move unsafe const static dyn impl ! ; , return Copy Clone Debug PartialEq where".split()
KEYWORDS = set(
    "as break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self "
    "Self static struct super trait true type unsafe use where while async await".split()
)
METHODS = (
    "len clone iter into_iter map filter collect unwrap expect push pop get get_mut insert remove as_ref as_mut as_str as_slice "
    "to_string to_owned to_vec into from next peek take replace unwrap_or unwrap_or_default ok err and_then ok_or is_some is_none "
    "chars bytes trim split lines parse sum product fold rev enumerate zip chain cloned copied max min sort contains keys values "
    "entry or_insert borrow borrow_mut lock read write join abs pow sqrt wrapping_add checked_add cmp eq partial_cmp hash deref"
).split()
# What the borrow checker says; without a code, its texts about lifetimes.
BORROWS = set("E0106 E0261 E0309 E0310 E0311 E0373 E0381 E0382 E0384 E0478 E0491 E0492 E0495 E0499 E0501 E0502 E0503 E0505 E0506 E0507 E0515 E0521 E0594 E0596 E0597 E0621 E0626 E0700 E0712 E0713 E0716 E0726".split())
LIFETIMES = re.compile("lifetime may not live long enough|does not live long|higher-ranked|one type is more general|borrowed data")


def words(text):
    return [m.group(0) for m in TOKEN.finditer(text)]


def is_name(word):
    return re.fullmatch(r"[A-Za-z_]\w*", word) is not None and word not in KEYWORDS


def other_name(rng, tokens, word):
    """Another name of the program that is written like `word`: a type for a type, a variable for a variable."""
    kind = word[0].isupper()
    names = sorted({t for t in tokens if is_name(t) and t != word and t[0].isupper() == kind})
    return rng.choice(names) if names else None


def drop_line(rng, text):
    lines = text.split("\n")
    spots = [i for i, line in enumerate(lines) if line.strip() and not line.strip().startswith(("//", "#!"))]
    if not spots:
        return None
    at = rng.choice(spots)
    return "\n".join(lines[:at] + lines[at + 1:]), f"{at + 1}: without `{lines[at].strip()[:90]}`"


def drop_block(rng, tokens):
    """An item, an arm or a statement with a block is gone: from the start of its line to the `}` that ends it."""
    opens = [i for i, t in enumerate(tokens) if t == "{"]
    if not opens:
        return None
    at = rng.choice(opens)
    end, depth = at, 0
    while end < len(tokens):
        depth += {"{": 1, "}": -1}.get(tokens[end], 0)
        if depth == 0:
            break
        end += 1
    start = at
    while start > 0 and "\n" not in tokens[start - 1]:
        start -= 1
    text = "".join(tokens[start:at]).strip()
    tokens[start:end + 1] = [""] * (end + 1 - start)
    return start, f"without the block of `{text[:90]}`"


def drop_bound(rng, tokens):
    """`: A + B` behind a name without its first bound, or without all."""
    spots = [i for i in range(1, len(tokens)) if tokens[i] == ":" and is_name(tokens[i - 1]) and tokens[i - 1][0].isupper()]
    if not spots:
        return None
    at = rng.choice(spots)
    end = at + 1
    while end < len(tokens) and tokens[end] not in (",", ">", "{", "+", ";", "="):
        end += 1
    if tokens[end] == "+" and rng.random() < 0.5:
        at, end = at + 1, end + 1
    gone = "".join(tokens[at:end])
    tokens[at:end] = [" "] + [""] * (end - at - 1)
    return at, f"without the bound `{gone}`"


def other_method(rng, tokens):
    """Another method is called, one that the program or another one has."""
    spots = [i for i in range(1, len(tokens) - 1) if tokens[i - 1] == "." and is_name(tokens[i])]
    if not spots:
        return None
    at = rng.choice(spots)
    old, tokens[at] = tokens[at], rng.choice(METHODS)
    return at, f"`.{old}` -> `.{tokens[at]}`"


def swap_arguments(rng, tokens):
    """`(a, b` becomes `(b, a`, if both are single words."""
    solid = [i for i, t in enumerate(tokens) if not t.isspace()]
    spots = []
    for a, b, c, d, e in zip(solid, solid[1:], solid[2:], solid[3:], solid[4:]):
        if tokens[a] in "(," and tokens[c] == "," and tokens[e] in ",)" and tokens[b] != tokens[d]:
            spots.append((b, d))
    if not spots:
        return None
    b, d = rng.choice(spots)
    tokens[b], tokens[d] = tokens[d], tokens[b]
    return b, f"`{tokens[d]}` and `{tokens[b]}` swapped"


def change_token(rng, tokens):
    """Changes or removes one token of `tokens`; returns its index and what was done."""
    kinds = {
        "gone": [i for i, t in enumerate(tokens) if t in REMOVABLE],
        "name": [i for i, t in enumerate(tokens) if is_name(t)],
        "type": [i for i, t in enumerate(tokens) if t in TYPES],
        "operator": [i for i, t in enumerate(tokens) if t in OPERATORS],
        "literal": [i for i, t in enumerate(tokens) if t[0].isdigit() or t in ("true", "false")],
        "more": [i for i, t in enumerate(tokens) if is_name(t) or t[0].isdigit()],
    }
    kind = rng.choice([k for k, spots in kinds.items() if spots] + ["name", "gone"])
    if not kinds[kind]:
        return None
    at = rng.choice(kinds[kind])
    old = tokens[at]
    new = {
        "gone": lambda: "",
        "name": lambda: other_name(rng, tokens, old),
        "type": lambda: rng.choice([t for t in TYPES if t != old]),
        "operator": lambda: rng.choice([t for t in OPERATORS if t != old]),
        "literal": lambda: rng.choice(["1.5", '"a"', "true", "'c'", "()", "-1", "300", "None"]),
        "more": lambda: rng.choice(["&", "*", "&mut ", "-", "!"]) + old,
    }[kind]()
    if new is None:
        return None
    tokens[at] = new
    return at, f"`{old}` -> `{new}`"


def mutate(text, seed):
    """The program with one change, and what was changed; `None` if there was nothing to change."""
    rng = random.Random(seed)
    how = rng.random()
    if how < 0.2:
        return drop_line(rng, text)
    tokens = words(text)
    ways = [(0.27, swap_arguments), (0.35, drop_block), (0.45, drop_bound), (0.55, other_method), (1, change_token)]
    done = next(way for limit, way in ways if how < limit)(rng, tokens)
    if done is None:
        return None
    at, what = done
    line = "".join(tokens[:at]).count("\n") + 1
    return "".join(tokens), f"{line}: {what}"


def run(cmd, folder):
    """The exit code of `cmd` and what it says; `None` if it takes too long."""
    try:
        done = subprocess.run(cmd, cwd=folder, capture_output=True, text=True, errors="replace", timeout=60)
    except subprocess.TimeoutExpired:
        return None, ""
    return done.returncode, done.stderr


def first_errors(said):
    """The errors in `said`: (code, line of the program, text)."""
    lines, found = said.split("\n"), []
    for i, line in enumerate(lines):
        head = re.match(r"error(?:\[(E\d+)\])?: (.*)", line)
        if head and "aborting due to" not in line:
            place = next((re.search(r"--> [^:]*:(\d+):", x) for x in lines[i + 1:i + 3] if "-->" in x), None)
            found.append((head.group(1) or "-", place.group(1) if place else "?", head.group(2)))
    return found


def only_borrows(errors):
    return all(code in BORROWS or LIFETIMES.search(text) for code, _, text in errors)


def valid(path, args, folder):
    """Do both take the program as it is?"""
    options = ["--edition", args.edition, path]
    name = "v" + os.path.splitext(os.path.basename(path))[0]
    theirs, _ = run([args.rustc, "-A", "warnings", *options, "-o", name + ".theirs"], folder)
    return theirs == 0 and run([args.cc, *options, "-o", name + ".ours"], folder)[0] == 0


def compare(job):
    """Compiles the changed program of `job` with both. Returns what to print, or `None`."""
    path, seed, args, folder = job
    changed = mutate(open(path).read(), seed)
    if changed is None:
        return "nothing", None
    text, what = changed
    name = f"m{seed}"
    with open(os.path.join(folder, name + ".rs"), "w") as f:
        f.write(text)
    options = ["--edition", args.edition, name + ".rs"]
    ours, we = run([args.cc, *options, "-o", name + ".ours"], folder)
    theirs, they = run([args.rustc, "-A", "warnings", *options, "-o", name + ".theirs"], folder)
    for ending in (".ours", ".theirs"):
        if os.path.exists(os.path.join(folder, name + ending)):
            os.unlink(os.path.join(folder, name + ending))
    if ours in (0, 1) and (theirs is None or (ours == 0) == (theirs == 0)):
        return "rejected by both" if ours else "accepted by both", None
    if not valid(path, args, folder):
        return "not valid before", None
    head = f"seed {seed} {os.path.basename(path)}:{what}\n"
    if ours is None or ours not in (0, 1):
        return "CRASH", f"CRASH {head}    exit {ours}: {we[-200:]}"
    if ours == 0:
        errors = first_errors(they)
        if errors and only_borrows(errors):
            return "borrows", None
        code, line, said = next((e for e in errors if e[0] not in BORROWS), ("?", "?", they[:200]))
        return f"MISSED {code}", f"MISSED {code} {head}    {line}: {said}"
    code, line, said = (first_errors(we) or [("?", "?", we[:200])])[0]
    return "ALARM", f"ALARM {head}    {line}: {said}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cc")
    parser.add_argument("programs", nargs="+")
    parser.add_argument("-n", type=int, default=200)
    parser.add_argument("-s", type=int, default=1)
    parser.add_argument("-j", type=int, default=3)
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--edition", default="2021")
    parser.add_argument("--keep", default="")
    args = parser.parse_args()
    args.cc = os.path.abspath(args.cc)
    programs = sorted(os.path.abspath(p) for p in args.programs)
    with tempfile.TemporaryDirectory() as scratch:
        folder = args.keep or scratch
        os.makedirs(folder, exist_ok=True)
        jobs = [(programs[seed % len(programs)], seed, args, folder) for seed in range(args.s, args.s + args.n)]
        counts = Counter()
        with ThreadPoolExecutor(args.j) as pool:
            for kind, text in pool.map(compare, jobs):
                counts[kind] += 1
                if text:
                    print(text, flush=True)
    print(", ".join(f"{n} {kind}" for kind, n in counts.most_common()))
    sys.exit(any(kind.startswith(("MISSED", "ALARM", "CRASH")) for kind in counts) or not counts["rejected by both"] + counts["accepted by both"])


if __name__ == "__main__":
    main()
