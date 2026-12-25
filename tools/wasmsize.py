#!/usr/bin/env python3
"""What a wasm module is made of.

    tools/wasmsize.py FILE..                  one line for each: bytes of the sections, how many fns
    tools/wasmsize.py --fns [-n 40] FILE      its largest fns, with their names if it has them
    tools/wasmsize.py --groups FILE OTHER     bytes of the fns by the module of the library that they are from, side by side
"""
import argparse
import collections
import re

SECTIONS = ["custom", "types", "imports", "functions", "table", "memory", "globals", "exports", "start", "elements", "code", "data", "count"]


def number(data, at):
    """An unsigned LEB128 number at `at`, and where it ends."""
    value = shift = 0
    while True:
        byte = data[at]
        at += 1
        value |= (byte & 127) << shift
        shift += 7
        if byte < 128:
            return value, at


def text(data, at):
    size, at = number(data, at)
    return data[at:at + size].decode("utf8", "replace"), at + size


class Module:
    def __init__(self, path):
        self.path = path
        self.data = open(path, "rb").read()
        self.sizes = collections.Counter()
        self.bodies = []  # (start, end) in the file
        self.names = {}
        self.imported = 0
        at = 8
        while at < len(self.data):
            kind = self.data[at]
            size, start = number(self.data, at + 1)
            self.section(kind, start, start + size)
            at = start + size

    def section(self, kind, at, end):
        name = SECTIONS[kind]
        if kind == 0:
            name, inside = text(self.data, at)
            if name == "name":
                self.read_names(inside, end)
        elif kind == 2:
            self.imported = self.count_imports(at)
        elif kind == 10:
            self.read_bodies(at)
        self.sizes[name] += end - at

    def count_imports(self, at):
        """Of fns; imports of other kinds are not expected."""
        return number(self.data, at)[0]

    def read_bodies(self, at):
        count, at = number(self.data, at)
        for _ in range(count):
            size, at = number(self.data, at)
            self.bodies.append((at, at + size))
            at += size

    def read_names(self, at, end):
        while at < end:
            kind = self.data[at]
            size, at = number(self.data, at + 1)
            if kind == 1:
                count, p = number(self.data, at)
                for _ in range(count):
                    index, p = number(self.data, p)
                    self.names[index], p = text(self.data, p)
            at += size

    def fns(self):
        """(bytes, name, content) of each."""
        for i, (start, end) in enumerate(self.bodies):
            yield end - start, plain(self.names.get(self.imported + i, f"#{i}")), self.data[start:end]


def plain(name):
    """`core::fmt::write` of the mangled name, as far as that is easy."""
    if name.startswith("_R"):
        return "::".join(identifiers(name))
    if name.startswith("_ZN"):
        parts, at = [], 3
        while m := re.match(r"\d+", name[at:]):
            at += len(m[0])
            parts.append(name[at:at + int(m[0])])
            at += int(m[0])
        name = "::".join(parts[:-1])
        for a, b in [("$LT$", "<"), ("$GT$", ">"), ("$u20$", " "), ("$RF$", "&"), ("$C$", ","), ("..", "::"), ("$u7b$", "{"), ("$u7d$", "}"), ("$BP$", "*"), ("$LP$", "("), ("$RP$", ")"), ("$u5b$", "["), ("$u5d$", "]"), ("$u27$", "'")]:
            name = name.replace(a, b)
    return name


def identifiers(name):
    """Those in a name that rustc made, in order: enough to see what it is."""
    name = re.sub(r"Cs[0-9A-Za-z]*_", "C", name[2:])
    out, at = [], 0
    while at < len(name):
        if m := re.match(r"s[0-9A-Za-z]*_|B[0-9A-Za-z]*_", name[at:]):
            at += len(m[0])
        elif m := re.match(r"([1-9]\d*)_?", name[at:]):
            at += len(m[0])
            out.append(name[at:at + int(m[1])])
            at += int(m[1])
        else:
            at += 1
    return out


def group(name):
    """The first two modules in it."""
    m = re.search(r"\b(core|alloc|std|dlmalloc|compiler_builtins|hashbrown|serde\w*|memchr|zmij|itoa)(::\w+)?", name)
    return m[0] if m else "other"


def overview(files):
    print(f"{'':24} {'file':>8} {'code':>8} {'data':>8} {'names':>8} {'rest':>8} {'fns':>6}")
    for path in files:
        m = Module(path)
        code, data, names = (m.sizes[k] for k in ("code", "data", "name"))
        print(f"{path[-24:]:24} {len(m.data):8} {code:8} {data:8} {names:8} {len(m.data) - code - data - names:8} {len(m.bodies):6}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--fns", action="store_true")
    parser.add_argument("--groups", action="store_true")
    parser.add_argument("-n", type=int, default=40)
    parser.add_argument("files", nargs="+")
    args = parser.parse_args()
    if args.fns:
        for size, name, _ in sorted(Module(args.files[0]).fns(), reverse=True)[:args.n]:
            print(f"{size:7} {name[:150]}")
    elif args.groups:
        tables = []
        for path in args.files:
            sums = collections.Counter()
            for size, name, _ in Module(path).fns():
                sums[group(name)] += size
            tables.append(sums)
        for name in sorted(set().union(*tables), key=lambda n: -tables[0][n]):
            print(" ".join(f"{t[name]:8}" for t in tables), name)
    else:
        overview(args.files)


if __name__ == "__main__":
    main()
