#!/usr/bin/env python3
"""sizes.py COMPILER [OPTIONS AND FILES OF THE COMPILER..] [-n LINES]: what a program consists of, by module and by fn, and what keeps it.
Reads what `--map` prints. `alone` is what would go if this one were not there: its own size and that of all that only it leads to."""
import argparse
import collections
import subprocess
import sys


class Piece:
    """The code of one fn, or a constant."""

    def __init__(self, line):
        head, refs = line.rstrip("\n").split("\t")
        self.id, size, self.name = head.split(" ", 2)
        self.size = int(size)
        self.refs = refs.split()

    def module(self):
        if self.id[0] == "o":
            return "constants"
        path = self.name.lstrip("<&").removeprefix("mut ").split("<")[0]
        return "::".join(path.split("::")[:2])


def read(command):
    text = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    pieces = [Piece(line) for line in text.splitlines() if "\t" in line]
    return {piece.id: piece for piece in pieces}


def postorder(pieces, root):
    """All that `root` leads to, each after what it leads to."""
    seen, order, stack = {root}, [], [(root, iter(pieces[root].refs))]
    while stack:
        at, rest = stack[-1]
        following = next((r for r in rest if r in pieces and r not in seen), None)
        if following is None:
            order.append(at)
            stack.pop()
        else:
            seen.add(following)
            stack.append((following, iter(pieces[following].refs)))
    return order


def dominators(pieces, root):
    """For each piece the last one that all ways to it pass (Cooper, Harvey, Kennedy)."""
    order = postorder(pieces, root)
    number = {piece: i for i, piece in enumerate(order)}
    before = collections.defaultdict(list)
    for piece in order:
        for to in pieces[piece].refs:
            if to in number:
                before[to].append(piece)
    above = {root: root}

    def common(a, b):
        while a != b:
            while number[a] < number[b]:
                a = above[a]
            while number[b] < number[a]:
                b = above[b]
        return a

    changed = True
    while changed:
        changed = False
        for piece in reversed(order[:-1]):
            new = None
            for other in before[piece]:
                if other in above:
                    new = other if new is None else common(other, new)
            if above.get(piece) != new:
                above[piece] = new
                changed = True
    return order, above


def add_starts(pieces):
    """What the linker keeps by itself, nobody refers to it: put below one that stands for all."""
    referred = {to for piece in pieces.values() for to in piece.refs}
    start = Piece("start 0 all\t")
    start.refs = ["c0"] + [name for name in pieces if name not in referred]
    pieces["start"] = start


def print_table(title, rows, lines):
    print(f"\n{title}")
    for row in rows[:lines]:
        print("  " + "  ".join(row)[:170])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-n", type=int, default=30, help="lines of each table")
    arguments, command = parser.parse_known_args()
    pieces = read([*command, "--map"])
    add_starts(pieces)
    order, above = dominators(pieces, "start")
    alone = {piece: pieces[piece].size for piece in pieces}
    for piece in order[:-1]:
        alone[above[piece]] += alone[piece]
    code = sum(p.size for p in pieces.values() if p.id[0] == "c")
    data = sum(p.size for p in pieces.values() if p.id[0] == "o")
    count = sum(p.id[0] == "c" for p in pieces.values())
    print(f"{count} fns, {code} bytes of code, {data} of constants and data")

    modules = collections.Counter()
    for piece in pieces.values():
        modules[piece.module()] += piece.size
    print_table("by module", [(f"{size:7}", name) for name, size in modules.most_common()], arguments.n)
    largest = sorted(pieces.values(), key=lambda p: -p.size)
    print_table("largest", [(f"{p.size:7}", f"alone {alone[p.id]:7}", p.name) for p in largest], arguments.n)
    keepers = sorted(order[:-1], key=lambda p: -alone[p])
    rows = [(f"{alone[p]:7}", f"itself {pieces[p].size:6}", pieces[p].name, f"<- {pieces[above[p]].name}") for p in keepers]
    print_table("alone, itself, name <- what keeps it", rows, arguments.n)


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.stderr)
