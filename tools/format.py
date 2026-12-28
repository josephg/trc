#!/usr/bin/env python3
"""Formats the compiler's own code: core/src, core/build.rs, every crate in a folder of its own in core/ (core/plan ..) and solve/src, with
core/rustfmt.toml.

    tools/format.py            formats all files
    tools/format.py --check    names what is not formatted, and changes nothing
    tools/format.py FILE..     only these

rustfmt leaves some things alone, which this does before and after it: comments and texts that are too long, comments between
code, and what is within macros.
"""
import argparse
import concurrent.futures
import glob
import os
import re
import subprocess
import sys
import textwrap
import tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONFIG = f"{ROOT}/core/rustfmt.toml"
WIDTH = 120
ROUNDS = 12
SHORTEST = 20  # what a part of a text has at least
# Generated: by tools/routines.sh, which compares it with what it would write, and by tools/unicode.py, mostly tables.
SKIP = {"core/src/routines.rs", "core/src/unicode.rs"}

TOKEN = re.compile(r"""(?P<line>//[^\n]*)|(?P<block>/\*)
    |(?P<raw>\b(?:br|cr|r)(?P<hashes>\#*)")|(?P<string>[bc]?"(?:\\.|[^"\\])*")
    |(?P<char>b?'(?:\\(?:u\{[^}]*\}|x..|.)|[^'\\\n])')|(?P<life>'\w+)
    |(?P<space>[ \t\n]+)|(?P<word>\w+)|(?P<sign>.)""", re.S | re.X)
OPENING, CLOSING = ("(", "[", "{"), (")", "]", "}")
IN_BLOCK = re.compile(r"/\*|\*/")
# Lines of a comment that begin something of their own: a list, a heading, a table, code.
OWN_LINE = re.compile(r"\s{2,}|\s*([-*+|#>]|\d+[.)]|```|\w+:\s|$)")
COMMENT_LINE = re.compile(r"( *)(//[/!]?)(?!/)(.*)")


class Token:
    __slots__ = ("kind", "text", "at")

    def __init__(self, kind, text, at):
        self.kind, self.text, self.at = kind, text, at


def tokens(text):
    found, at = [], 0
    while at < len(text):
        match = TOKEN.match(text, at)
        kind, end = match.lastgroup, match.end()
        if match["raw"] is not None:
            kind = "raw"
            end = text.index('"' + match["hashes"], end) + 1 + len(match["hashes"])
        elif kind == "block":
            end = end_of_block(text, end)
        found.append(Token(kind, text[at:end], at))
        at = end
    return found


def end_of_block(text, at):
    """Blocks of comments are nested."""
    depth = 1
    while depth:
        mark = IN_BLOCK.search(text, at)
        depth += 1 if mark[0] == "/*" else -1
        at = mark.end()
    return at


def indent_of(line):
    return line[: len(line) - len(line.lstrip())]


def lines_within(text, kinds):
    """The numbers of the lines that begin within a token of these kinds."""
    inside = set()
    for token in tokens(text):
        if token.kind in kinds and "\n" in token.text:
            first = text.count("\n", 0, token.at)
            inside.update(range(first + 1, first + 1 + token.text.count("\n")))
    return inside


# ---- comments between code get lines of their own ----


def as_lines(comment):
    """The text of a `/* .. */` as `//`, that of a `/** .. */` as `///`."""
    doc = comment.startswith("/**") and comment != "/**/"
    body = comment[3 if doc else 2 : -2]
    return [("/// " if doc else "// ") + x.strip().removeprefix("* ") for x in body.split("\n") if x.strip()]


def begins_line(found, i):
    return i == 0 or found[i - 1].kind == "space" and "\n" in found[i - 1].text


def free_comments(text):
    """`a: T /* x */, b: U` becomes `a: T, // x` and `b: U`; `/** x */ b: U` has its comment above."""
    found, out, open_brackets, i = tokens(text), [], [], 0
    while i < len(found):
        token = found[i]
        i += 1
        if token.kind == "sign" and token.text in "([{":
            open_brackets.append(token.text)
        elif token.kind == "sign" and token.text in ")]}" and open_brackets:
            open_brackets.pop()
        if token.kind != "block":
            out.append(token.text)
            continue
        lines = as_lines(token.text)
        behind = " ".join(["//", *(x.lstrip("/ ") for x in lines)]) + "\n"
        after = found[i].text if i < len(found) else "\n"
        closes = after.isspace() and i + 1 < len(found) and found[i + 1].text == "}"
        # In a list with braces it belongs to what comes next.
        begins = begins_line(found, i - 1) or open_brackets[-1:] == ["{"] and "".join(out[-2:]).strip()[-1:] == ","
        if token.text.startswith("/**") or begins:
            out.append("\n" + "\n".join(lines) + "\n")
        elif after == ",":
            out.append(", " + behind)
            i += 1
        elif "\n" in after or closes:
            out.append(behind)
        else:
            out.append(token.text)
    return "".join(out)


def raise_comments(text):
    """A comment behind code goes above it if the line is too long."""
    found = tokens(text)
    behind = {x.at for i, x in enumerate(found) if x.kind == "line" and not begins_line(found, i)}
    out, at = [], 0
    for line in text.split("\n"):
        comment = next((x for x in range(len(line)) if at + x in behind), None) if len(line) > WIDTH else None
        out += [line] if comment is None else [indent_of(line) + line[comment:], line[:comment].rstrip()]
        at += len(line) + 1
    return "\n".join(out)


def wrap_comments(text):
    """Fills the paragraphs of comments that have a line that is too long."""
    inside, lines, out, i = lines_within(text, ("string", "raw", "block")), text.split("\n"), [], 0
    while i < len(lines):
        paragraph = paragraph_at(lines, i, inside)
        out += filled(paragraph) if any(len(x) > WIDTH for x in paragraph) else paragraph or [lines[i]]
        i += max(1, len(paragraph))
    return "\n".join(out)


def paragraph_at(lines, i, inside):
    first = COMMENT_LINE.fullmatch(lines[i])
    if i in inside or not first:
        return []
    end = i + 1
    while end < len(lines) and end not in inside:
        more = COMMENT_LINE.fullmatch(lines[end])
        if not more or more[1] != first[1] or more[2] != first[2] or OWN_LINE.match(more[3][1:]):
            break
        end += 1
    return lines[i:end]


def filled(paragraph):
    indent, mark, text = COMMENT_LINE.fullmatch(paragraph[0]).groups()
    words = " ".join([text.strip(), *(COMMENT_LINE.fullmatch(x)[3].strip() for x in paragraph[1:])])
    start = f"{indent}{mark}{indent_of(text) or ' '}"
    # The further lines of a list are indented.
    item = re.match(r"([-*+]|\d+[.)]) ", words)
    further = start + " " * (item.end() if item else 0)
    return textwrap.wrap(words, WIDTH, initial_indent=start, subsequent_indent=further, break_long_words=False, break_on_hyphens=False)


# ---- code that rustfmt does not break ----


def break_strings(text):
    """A long text goes on in the next line, behind a `\\`, which takes away the spaces there."""
    out = []
    for token in tokens(text):
        part = broken_string(token, text) if token.kind == "string" else token.text
        if part.startswith("\n") and token.kind == "string":
            out[-1] = out[-1].rstrip(" ")
        out.append(part)
    return "".join(out)


def broken_string(token, text):
    begin = text.rfind("\n", 0, token.at) + 1
    end = token.at + len(token.text)
    if "\n" in token.text or end - begin < WIDTH:
        return token.text
    line = text[begin : token.at]
    indent = indent_of(line) + "    "
    parts, room, rest = [], WIDTH - 2 - len(line), token.text
    if room < SHORTEST:
        parts, room = ["\n" + indent], WIDTH - 2 - len(indent)
    while len(rest) > room:
        cut = place_to_cut(rest, room)
        if not cut:
            break
        parts.append(rest[:cut] + "\\\n" + indent)
        rest, room = rest[cut:], WIDTH - 2 - len(indent)
    return "".join(parts) + rest


def place_to_cut(text, room):
    """Behind a space, but not before another one: what follows a `\\` loses the spaces it begins with."""
    cut = text.rfind(" ", 0, max(room, 0)) + 1
    while cut and text[cut : cut + 1] in (" ", "\\"):
        cut = text.rfind(" ", 0, cut - 1) + 1
    return cut if cut >= SHORTEST else 0


def break_macros(text):
    """Breaks the long lines that rustfmt left within macros: a statement in each, or where a condition or a list goes on."""
    out, stack = [], []
    inside = lines_within(text, ("string", "raw", "block"))
    by_line = tokens_by_line(text)
    for i, line in enumerate(text.split("\n")):
        stack, in_macro = macros_open(by_line[i], stack)
        if len(line) <= WIDTH or i in inside or not in_macro:
            out.append(line)
        else:
            out += statements(line) or conditions(line, by_line[i])
    return "\n".join(out)


def tokens_by_line(text):
    lines = [[]]
    for token in tokens(text):
        first, *more = token.text.split("\n")
        lines[-1].append(first)
        lines += [[x] for x in more]
    return lines


def macros_open(parts, stack):
    """The open brackets after this line, True for those of a macro, and whether any of the line is within a macro."""
    stack, seen = list(stack), any(stack)
    for i, part in enumerate(parts):
        if part in CLOSING and stack:
            stack.pop()
        elif part in OPENING:
            before = "".join(parts[max(i - 5, 0) : i]).rstrip()
            stack.append(before.endswith("!") or bool(re.search(r"macro_rules! ?\w+$", before)))
            seen = seen or stack[-1]
    return stack, seen


def depths(parts):
    """How many brackets are open before each part, or None if they do not match."""
    found, depth = [], 0
    for part in parts:
        depth -= part in CLOSING
        if depth < 0:
            return None
        found.append(depth)
        depth += part in OPENING
    return found if depth == 0 else None


def statements(line):
    """The line as several, with a statement or an item in each; None if it is one that has no block."""
    indent, parts = indent_of(line), [x.text for x in tokens(line.strip())]
    depth = depths(parts)
    if depth is None or parts[-1].startswith("//"):
        return None
    ends = [i + 1 for i in range(len(parts) - 2) if depth[i] == 0 and ends_statement(parts, i)]
    if ends:
        pieces = ["".join(parts[a:b]).strip() for a, b in zip([0, *ends], [*ends, len(parts)])]
        return [y for x in pieces for y in lines_of(indent + x)]
    blocks = blocks_of(parts, depth)
    if not blocks:
        return None
    if "else" not in parts:
        blocks = [max(blocks, key=lambda x: len("".join(parts[x[0] : x[1]])))]
    out, at = [], 0
    for begin, end in blocks:
        inner = "".join(parts[begin + 1 : end]).strip()
        out.append(indent + "".join(parts[at : begin + 1]).strip())
        out += lines_of(indent + "    " + inner) if inner else []
        at = end
    return out + [indent + "".join(parts[at:]).strip()]


def blocks_of(parts, depth):
    """Where the outermost `{..}` and `$(..)` begin and end."""
    found = []
    for i, part in enumerate(parts):
        if depth[i] == 0 and (part == "{" or part == "(" and i and parts[i - 1] == "$"):
            found.append((i, next(j for j in range(i + 1, len(parts)) if depth[j] == 0 and parts[j] in CLOSING)))
    return found


def ends_statement(parts, i):
    if parts[i] == ";":
        return True
    after = parts[i + 2]
    return parts[i] in ("}", "*") and parts[i + 1] == " " and after in ("#", "$", "fn", "default", "if", "while", "let", "impl", "mod")


def lines_of(line):
    return (statements(line) if len(line) > WIDTH else None) or [line]


def conditions(line, parts):
    """The line in two, before `if`, `&&`, `||` or `|` or behind a comma, as far outside as possible."""
    places, depth, at = [], 0, 0
    for i, part in enumerate(parts):
        depth += (part in OPENING) - (part in CLOSING)
        after = "".join(parts[i + 1 : i + 3])
        if part == " " and i and at <= WIDTH and (parts[i - 1] == "," or after in ("&&", "||", "| ", "if ")):
            places.append((depth, -at))
        at += len(part)
    if not places:
        return [line]
    at = -min(places)[1]
    return [line[:at], f"{indent_of(line)}    {line[at + 1 :]}"]


# ---- all of it ----


def edition_of(name):
    """That of the crate to which a file belongs, by the nearest Cargo.toml above it."""
    folder = os.path.dirname(os.path.join(ROOT, name))
    while not os.path.exists(f"{folder}/Cargo.toml"):
        if folder in (ROOT, os.path.dirname(folder)):
            raise SystemExit(f"format.py: {name}: there is no Cargo.toml above it")
        folder = os.path.dirname(folder)
    with open(f"{folder}/Cargo.toml", "rb") as f:
        edition = tomllib.load(f).get("package", {}).get("edition")
    if not isinstance(edition, str):
        raise SystemExit(f"format.py: {name}: {folder}/Cargo.toml names no edition")
    return edition


def rustfmt(text, name):
    # The edition says what is Rust, the style how it looks: that is the same everywhere.
    command = ["rustfmt", "--edition", edition_of(name), "--config-path", CONFIG, "--config", "style_edition=2021"]
    # The tests choose the toolchain of the Rust that we follow, which may be without rustfmt.
    environment = {name: value for name, value in os.environ.items() if name != "RUSTUP_TOOLCHAIN"}
    done = subprocess.run(command, input=text, capture_output=True, text=True, env=environment)
    if done.returncode != 0:
        raise SystemExit(f"format.py: {name}: rustfmt fails\n{done.stderr[:3000]}")
    return done.stdout


def formatted(text, name):
    for _ in range(ROUNDS):
        before = text
        text = rustfmt(free_comments(text), name)
        for step in (raise_comments, wrap_comments, break_macros, break_strings):
            text = step(text)
        if text == before:
            return text
    raise SystemExit(f"format.py: {name} is another one after each round")


def is_ours(path):
    return re.fullmatch(r"(core/(?!target/)([\w-]+/)*((src|tests)/.*|build)|solve/src/.*)\.rs", path) and path not in SKIP


def all_files():
    return sorted(x for folder in ("core", "solve") for x in glob.glob(f"{folder}/**/*.rs", root_dir=ROOT, recursive=True) if is_ours(x))


def format_file(path):
    """The old and the new text of a file, or what is wrong."""
    with open(f"{ROOT}/{path}") as f:
        old = f.read()
    try:
        return old, formatted(old, path)
    except SystemExit as problem:
        return old, problem


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    paths = [os.path.relpath(os.path.abspath(x), ROOT) for x in args.files] or all_files()
    changed = failed = 0
    with concurrent.futures.ProcessPoolExecutor() as pool:
        for path, (old, new) in zip(paths, pool.map(format_file, paths)):
            if isinstance(new, SystemExit):
                print(new)
                failed += 1
            elif old != new:
                changed += 1
                if args.check:
                    print(f"not formatted: {path} (tools/format.py mends it)")
                else:
                    with open(f"{ROOT}/{path}", "w") as f:
                        f.write(new)
    print(f"{len(paths)} files, {changed} {'to format' if args.check else 'changed'}, {failed} failed")
    return bool(failed or args.check and changed)


if __name__ == "__main__":
    sys.exit(main())
