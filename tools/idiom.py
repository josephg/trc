#!/usr/bin/env python3
"""Counts what core/src should have less of: numbers that say nothing of what they are, and state that is reset by hand.

    tools/idiom.py            all kinds, with the files that have the most of each
    tools/idiom.py KIND       each file with that kind
"""
import collections
import os
import re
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
    "token-back": (r"\b(?:q|p|i|at|t) -= 1\b", "a walk backwards by hand"),
}


def count():
    found = {kind: collections.Counter() for kind in KINDS}
    for folder, _, names in os.walk(SRC):
        for name in sorted(names):
            if not name.endswith(".rs"):
                continue
            path = os.path.join(folder, name)
            with open(path, encoding="utf-8") as f:
                text = f.read()
            code = "\n".join(line.split("//", 1)[0] for line in text.split("\n"))
            for kind, (pattern, _) in KINDS.items():
                n = len(re.findall(pattern, text if kind == "plus-one" else code))
                if n:
                    found[kind][os.path.relpath(path, SRC)] = n
    return found


def main():
    found = count()
    if len(sys.argv) > 1:
        for name, n in found[sys.argv[1]].most_common():
            print(f"{n:6} {name}")
        return
    for kind, (_, what) in KINDS.items():
        most = ", ".join(f"{name} {n}" for name, n in found[kind].most_common(5))
        print(f"{sum(found[kind].values()):6} {kind:15} {what}\n{'':22} {most}")


main()
