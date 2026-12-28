#!/usr/bin/env python3
"""Counts what core/src should have less of: numbers that say nothing of what they are, and state that is reset by hand.

    tools/idiom.py            all kinds, with the files that have the most of each
    tools/idiom.py KIND       each file with that kind
    tools/idiom.py --new [BASE [COMMIT]]  what the work tree, or COMMIT, has more of than BASE (where it left main), with the new
                              lines, unless it has fewer of all together; ends with 1 if there is something. tools/land.sh refuses such a branch, unless one of its commits
                              says why it has to be: a line `Old forms: REASON`.
"""
import collections
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "core", "src")

KINDS = {
    "index-cast": (r"\[[^\[\]]*\bas usize\b[^\[\]]*\]", "a table indexed by a number cast on the spot"),
    "sentinel": (r"\b(?:NONE|NOREF|NOWN|UNKNOWN|NOTAG)\b|u32::MAX\b", "a number that means `none`"),
    "token-kind": (r"& 63\b", "the kind of a token cut out by hand"),
    "token-payload": (r">> 6\b|<< 6\b", "the payload of a token cut out by hand"),
    "plus-one": (r"// .*\+ 1\b|/// .*\+ 1\b", "a field that holds a number + 1, by its comment"),
    "flag-in-number": (r"[&|] ?!?\(?(?:BASE|LOCAL|LEN|OPAQUE|CLOF|IMPLF|BIND|LEAK|HEAD|BLOCK|SCOPE|EXT|TYOWN|TROWN|ROBJ|IN_CONST|GC)\b", "a flag or mask in a number"),
    "bare-u32-fn": (r"\bfn \w+(?:<[^>]*>)?\((?:[^()]*:\s*u32\b){3}", "a fn with three or more parameters `u32`"),
    "number-tuple": (r"\((?:u8|u16|u32|u64|usize|bool|Ty|Ref|Def)(?:, (?:u8|u16|u32|u64|usize|bool|Ty|Ref|Def))+\)", "a tuple of numbers without names"),
    "save-restore": (r"\bmem::(?:take|replace|swap)\(", "state saved and restored by hand"),
    "raw-pointer": (r"\*(?:mut|const) [A-Za-z\[(]", "a raw pointer type"),
    "unsafe": (r"\bunsafe\b", "`unsafe`"),
    "table-mut": (r"\.at\([^()]*(?:\([^()]*\)[^()]*)*\)\.\w+ (?:[-+|&]?=)[^=]", "a row of a shared table changed through `VArr::at`"),
    "zero-is-none": (r"\b(?:tk|tok|at|place|q|p|f|i|it|tr|def|body)(?:\(\))? [!=]= 0\b", "0 for `none`"),
    "token-back": (r"\b(?:q|p|i|at|t) -= 1\b", "a walk backwards by hand"),
}

# There is nothing better to write yet: the first goes as each table gets a key of its own, the other with a type for types.
NOT_YET = ("index-cast", "flag-in-number")


def numbers(text):
    """{kind: how often it is in the text of a file}"""
    code = "\n".join(line.split("//", 1)[0] for line in text.split("\n"))
    return {kind: len(re.findall(pattern, text if kind == "plus-one" else code)) for kind, (pattern, _) in KINDS.items()}


def git(*arguments):
    return subprocess.run(["git", *arguments], cwd=ROOT, capture_output=True, text=True, errors="replace", check=True).stdout


def text_at(commit, name):
    """The text of a file in a commit, or in the work tree; empty if it is not there."""
    if commit:
        return subprocess.run(["git", "show", f"{commit}:{name}"], cwd=ROOT, capture_output=True, text=True).stdout
    path = os.path.join(ROOT, name)
    return open(path, encoding="utf-8").read() if os.path.exists(path) else ""


def new(base, commit=None):
    """The kinds that there are more of than at `base`, each with the new lines that have it."""
    more = collections.Counter()
    lines = collections.defaultdict(list)
    for name in git("diff", "--name-only", "--no-renames", base, *([commit] if commit else []), "--", "core/src").split():
        if not name.endswith(".rs"):
            continue
        before, now = text_at(base, name), text_at(commit, name)
        old, number = numbers(before), numbers(now)
        for kind in KINDS:
            more[kind] += number[kind] - old[kind]
        known = collections.Counter(line.strip() for line in before.split("\n"))
        for i, line in enumerate(now.split("\n"), 1):
            known[line.strip()] -= 1
            if known[line.strip()] < 0:
                for kind, n in numbers(line).items():
                    if n:
                        lines[kind].append(f"{name}:{i}: {line.strip()[:150]}")
    counted = {kind: n for kind, n in more.items() if kind not in NOT_YET}
    # Who takes out more than they bring may still have to ask an old field in the old way.
    if sum(counted.values()) < 0:
        return {}
    return {kind: (n, lines[kind]) for kind, n in counted.items() if n > 0}


def count():
    found = {kind: collections.Counter() for kind in KINDS}
    for folder, _, names in os.walk(SRC):
        for name in sorted(names):
            if not name.endswith(".rs"):
                continue
            path = os.path.join(folder, name)
            with open(path, encoding="utf-8") as f:
                text = f.read()
            for kind, n in numbers(text).items():
                if n:
                    found[kind][os.path.relpath(path, SRC)] = n
    return found


def reason(base, commit):
    """Why a branch may have more of them, by its own commits."""
    return re.findall(r"^Old forms: *(\S.*)$", git("log", "--format=%B", f"{base}..{commit}"), re.M)


def main():
    if sys.argv[1:2] == ["--new"]:
        commit = sys.argv[3] if len(sys.argv) > 3 else None
        base = sys.argv[2] if len(sys.argv) > 2 else git("merge-base", "main", "HEAD").strip()
        grown = new(base, commit)
        for kind, (n, lines) in grown.items():
            print(f"{n} more of {kind}: {KINDS[kind][1]}", *lines[:12], *(["..."] if len(lines) > 12 else []), sep="\n    ")
        why = reason(base, commit) if grown and commit else []
        if why:
            print("allowed:", *why)
            return 0
        if grown:
            print("See `Data in the compiler` in docs/WORKING.md for what to write in place of these.")
        return 1 if grown else 0
    found = count()
    if len(sys.argv) > 1:
        for name, n in found[sys.argv[1]].most_common():
            print(f"{n:6} {name}")
        return
    for kind, (_, what) in KINDS.items():
        most = ", ".join(f"{name} {n}" for name, n in found[kind].most_common(5))
        print(f"{sum(found[kind].values()):6} {kind:15} {what}\n{'':22} {most}")


if __name__ == "__main__":
    sys.exit(main())
