#!/usr/bin/env python3
"""borrowfuzz.py --cc COMPILER [-n N] [-s SEED] [-j JOBS] [--tmp DIR] : breaks one borrow or move in a real crate, and asks rustc what it says of that.

The crates are those of tests/realcrates.txt that the registry has. One fn gets one change: a `mut` or `.clone()` goes, a statement is there twice or later,
a variable is moved before it is used, borrowed over a statement, and so on. Then derust must reject what rustc rejects, and accept what rustc accepts.
Prints how many programs were what:
  valid, wrong   rustc and derust agree
  FALSE          only derust rejects it, and only with its borrow checker
  MISSED         only rustc rejects it, for a reason in DONE
  later          the same for a reason that derust does not look for yet
  other          rustc has another error, or derust cannot compile the program anyway
The changed file of each FALSE and MISSED is kept in DIR, with what was said about it at its end.
"""
import argparse
import collections
import json
import multiprocessing
import os
import random
import re
import shutil
import subprocess
import tempfile

import borrowcheck
import realcrates
import rustversion  # rustc of the version that we follow

# What derust's borrow checker finds: moves, values that are not there, and changes of what cannot be changed.
DONE = {"E0381", "E0382", "E0384", "E0594", "E0596", "E0507", "E0508", "E0509"}
# And what it will find: loans and lifetimes.
LATER = {"E0499", "E0502", "E0503", "E0505", "E0506", "E0510", "E0515", "E0597", "E0716", "E0713", "E0500", "E0501", "E0524", "E0521", "E0373", "E0310", "E0309", "E0626", "E0700"}

TOKEN = re.compile(r"""//[^\n]*|/\*.*?\*/|r(\#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?'(?:\\.[^']*|[^'\\])'|'?[A-Za-z_]\w*|\d[\w.]*|\s+|[^\w\s]""", re.S)


# ------------------------------------------------------------ reading Rust, roughly
def tokens(text):
    """(start, end, text) of all tokens but blanks and comments."""
    return [(m.start(), m.end(), m[0]) for m in TOKEN.finditer(text) if not m[0].isspace() and not m[0].startswith(("//", "/*"))]


def close_of(toks, i):
    """The partner of the bracket at `i`, or None."""
    depth = 0
    for j in range(i, len(toks)):
        depth += (toks[j][2] in "([{") - (toks[j][2] in ")]}")
        if depth == 0:
            return j
    return None


def bodies(toks):
    """Of each fn: its `fn`, and the braces of its body."""
    for i in range(len(toks) - 1):
        if toks[i][2] != "fn" or not re.match(r"[A-Za-z_]", toks[i + 1][2]):
            continue
        j = i
        while j < len(toks) and toks[j][2] not in "{;":
            if toks[j][2] in "([":
                j = close_of(toks, j) or len(toks)
            j += 1
        if j < len(toks) and toks[j][2] == "{" and (end := close_of(toks, j)):
            yield i, j, end


def statements(toks, a, b):
    """The statements that end in `;` in the block a..b, and those of blocks in it: first and last token."""
    found, i, start = [], a + 1, a + 1
    while i < b:
        t = toks[i][2]
        if t in "([{":
            end = close_of(toks, i)
            if end is None:
                return found
            if t == "{":
                found += statements(toks, i, end)
            i = end
            if t == "{" and i + 1 < b and toks[i + 1][2] not in (";", ".", "?", ")", ",", "else", "as", "}"):
                start = i + 1
        elif t == ";":
            found.append((start, i))
            start = i + 1
        i += 1
    return found


def names(toks, a, b):
    """Variables that are bound by `let` or as parameters in a..b."""
    found = [toks[i + 1 + (toks[i + 1][2] == "mut")][2] for i in range(a, b - 2) if toks[i][2] == "let"]
    found += [toks[i][2] for i in range(a, b - 1) if toks[i + 1][2] == ":" and toks[i + 2][2] != ":" and toks[i - 1][2] in ("(", ",", "mut")]
    return [n for n in found if re.fullmatch(r"[a-z_]\w*", n) and n not in ("mut", "ref", "_")]


# ------------------------------------------------------------ changing it
class Fn:
    """A fn of a file, in which one thing is changed. Each change gives the new text, or None if there is no place for it."""

    def __init__(self, text, rng):
        self.text, self.rng, self.toks = text, rng, tokens(text)
        found = list(bodies(self.toks))
        self.start, self.open, self.close = rng.choice(found) if found else (0, 0, 0)
        self.statements = statements(self.toks, self.open, self.close) if found else []

    def cut(self, places, count=1):
        """Without the `count` tokens at one of `places`."""
        if not places:
            return None
        i = self.rng.choice(places)
        return self.text[: self.toks[i][0]] + self.text[self.toks[i + count - 1][1] :]

    def range(self, s):
        return self.toks[s[0]][0], self.toks[s[1]][1]

    def drop_mut(self):
        return self.cut([i for i in range(self.start, self.close) if self.toks[i][2] == "mut"])

    def no_clone(self):
        return self.cut([i for i in range(self.open, self.close - 3) if [t[2] for t in self.toks[i : i + 4]] == [".", "clone", "(", ")"]], 4)

    def no_lifetime(self):
        return self.cut([i for i in range(self.start + 2, self.open) if self.toks[i][2].startswith("'") and self.toks[i - 1][2] == "&"])

    def ref_to_mut(self):
        toks = self.toks
        places = [i for i in range(self.open, self.close) if toks[i][2] == "&" and toks[i + 1][2] not in ("&", "mut", "[") and toks[i - 1][2] in ("(", ",", "=")]
        if not places:
            return None
        end = toks[self.rng.choice(places)][1]
        return self.text[:end] + "mut " + self.text[end:]

    def twice(self):
        if not self.statements:
            return None
        x, y = self.range(self.rng.choice(self.statements))
        return self.text[:y] + " " + self.text[x:y] + self.text[y:]

    def swap(self):
        pairs = [(p, q) for p, q in zip(self.statements, self.statements[1:]) if p[1] + 1 == q[0]]
        if not pairs:
            return None
        p, q = self.rng.choice(pairs)
        (x, y), (z, w), text = self.range(p), self.range(q), self.text
        return text[:x] + text[z:w] + " " + text[x:y] + text[w:]

    def around(self, before, after=""):
        """A statement with something before and after it, in which @ is a variable: mostly one that the statement has."""
        toks = self.toks
        known = names(toks, self.start, self.close) + ["self"] * any(t[2] == "self" for t in toks[self.start : self.open])
        if not known or not self.statements:
            return None
        s = self.rng.choice(self.statements)
        inside = {t[2] for t in toks[s[0] : s[1]]}
        name = self.rng.choice([n for n in known if n in inside] or known)
        x, y = self.range(s)
        return self.text[:x] + before.replace("@", name) + self.text[x:y] + after.replace("@", name) + self.text[y:]

    def change(self):
        kinds = {
            "drop mut": self.drop_mut,
            "no clone": self.no_clone,
            "no lifetime": self.no_lifetime,
            "& to &mut": self.ref_to_mut,
            "twice": self.twice,
            "swap": self.swap,
            "use after": lambda: self.around("", " let _u_ = &@;"),
            "drop before": lambda: self.around("drop(@); "),
            "move in loop": lambda: self.around("for _ in 0..2 { drop(@); } "),
            "&mut over": lambda: self.around("let h_ = &mut @; ", " let _ = &*h_;"),
            "& over": lambda: self.around("let h_ = &@; ", " let _ = &*h_;"),
        }
        kind = self.rng.choice(list(kinds))
        return kind, kinds[kind]()


# ------------------------------------------------------------ asking the compilers
class Crate:
    def __init__(self, folder):
        self.folder = folder
        self.options, self.root, self.env = realcrates.setup(folder)

    def files(self):
        top = os.path.dirname(self.root)
        found = [os.path.join(p, f) for p, _, files in os.walk(top) for f in files if f.endswith(".rs") and "tests" not in p]
        return sorted(f for f in found if os.path.getsize(f) < 200_000)

    def copy(self, to):
        """The same crate in another folder."""
        shutil.copytree(self.folder, to, ignore=shutil.ignore_patterns("tests", "benches", "target", "examples"))
        other = object.__new__(Crate)
        other.folder, other.options = to, self.options
        other.root = os.path.join(to, os.path.relpath(self.root, self.folder))
        other.env = {**self.env, "CARGO_MANIFEST_DIR": to}
        return other

    def compile(self, command, more):
        command = [*command, *self.options, self.root, *more]
        try:
            return subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=60, env={**os.environ, **self.env})
        except subprocess.TimeoutExpired:
            return subprocess.CompletedProcess(command, 124, "", "error: no end")


def ask_rustc(crate, tmp):
    """The errors of rustc's borrow checker as (code, text), or None if there is another one."""
    r = crate.compile(["rustc"], ["--emit=metadata", "--out-dir", tmp, "--error-format=json", "--cap-lints", "allow"])
    if r.returncode == 0:
        return []
    said = [json.loads(x) for x in r.stderr.splitlines() if x.startswith("{")]
    errors = [e for e in said if e["level"] == "error" and e["spans"]]
    found = [("lifetime" if "lifetime may not live long enough" in e["message"] else (e["code"] or {}).get("code") or "", place(e)) for e in errors]
    return found if found and all(code in DONE | LATER | {"lifetime"} for code, _ in found) else None


def place(error):
    s = next(s for s in error["spans"] if s["is_primary"])
    return f"{error['message']} at {os.path.basename(s['file_name'])}:{s['line_start']}"


def ask_derust(crate, cc, tmp, checker):
    r = crate.compile([cc], ["-o", tmp + "/x", "-j", "1", "--cap-lints", "allow", "-C", f"borrowck={checker}"])
    return r.returncode == 0 and "panicked at" not in r.stderr, r.stderr.strip()[:300]


def judge(crate, cc, tmp):
    """What the changed crate is, and what was said about it."""
    errors = ask_rustc(crate, tmp)
    if errors is None:
        return "other", ""
    good, text = ask_derust(crate, cc, tmp, "yes")
    if good:
        if not errors:
            return "valid", ""
        now = [e for e in errors if e[0] in DONE]
        return ("MISSED", str(now[0])) if now else ("later", "")
    if errors:
        return "wrong", ""
    return ("FALSE", text) if ask_derust(crate, cc, tmp, "no")[0] else ("other", "")


# ------------------------------------------------------------ all of it
def one(work):
    seed, folders, cc, keep = work
    rng = random.Random(seed)
    crate = Crate(rng.choice(folders))
    for _ in range(40):
        file = rng.choice(crate.files())
        kind, text = Fn(open(file, errors="replace").read(), rng).change()
        if text:
            break
    else:
        return "other", None
    tmp = tempfile.mkdtemp(prefix="borrow")
    try:
        copy = crate.copy(tmp + "/c")
        name = os.path.relpath(file, crate.folder)
        with open(os.path.join(copy.folder, name), "w") as f:
            f.write(text)
        what, said = judge(copy, cc, tmp)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    if what not in ("FALSE", "MISSED"):
        return what, None
    about = f"seed {seed}: {what}, {kind} in {os.path.basename(crate.folder)}/{name}: {said}"
    with open(f"{keep}/{seed}.rs", "w") as f:
        f.write(text + "\n// " + about.replace("\n", "\n// ") + "\n")
    return what, about


def crates():
    """The folders of those that derust compiles."""
    lines = [x.split() for x in open(realcrates.LIST) if not x.startswith("#")]
    found = [realcrates.where(f"{name}-{version}") for name, version, how in lines if how == "ok"]
    return [f for f in found if f and realcrates.setup(f)]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--cc", required=True)
    p.add_argument("-n", type=int, default=100)
    p.add_argument("-s", type=int, default=0)
    p.add_argument("-j", type=int, default=4)
    p.add_argument("--tmp")
    a = p.parse_args()
    borrowcheck.or_not_run()
    keep = a.tmp or tempfile.mkdtemp(prefix="borrowfuzz")
    os.makedirs(keep, exist_ok=True)
    folders = crates()
    if not folders:
        raise SystemExit("no crates in the registry")
    count = collections.Counter()
    with multiprocessing.Pool(a.j) as pool:
        for what, about in pool.imap_unordered(one, [(a.s + i, folders, a.cc, keep) for i in range(a.n)]):
            count[what] += 1
            if about:
                print(about, flush=True)
    print(dict(count))
    return 1 if count["FALSE"] or count["MISSED"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
