#!/usr/bin/env python3
"""Splits programs of one file into several crates, which must do the same.

    tools/cratefuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [--target T] [--tmp DIR] [--keep] [-v] [files..]

The programs are those of tests/ that are one file. Random items move into one or two libraries, with everything that
they need. What moves becomes `pub`, a macro is exported and may name things by `$crate`. Some programs are changed
at the new border: arguments go through a macro of the library, receivers of methods through a type with `Deref`,
values of a `let` through a closure whose type only its use tells; fns get `#[inline]`. In one of seven a macro crate
takes part: a derive, an attribute, and a macro like a fn.

Every crate is made with or without -O, with -j 1 or -j 8, as it comes. The program must print what the one of a single
file prints. rustc checks every split. One that it rejects does not count: `invalid`.

At the end: how many of each result, and `splits accepted by rustc: N of M`. The seed alone decides what is made, given
the same files. A failure keeps its directory, with the commands in `commands`.
"""
import argparse
import collections
import concurrent.futures
import glob
import os
import random
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading

import filefuzz
import made
from filefuzz import MACROS, Toks, edit, items, vis
import rustversion  # rustc of the version that we follow

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIRECTORIES = ("run", "run_*", "spec_*", "realstd")
# What these print depends on where they stand.
UNFIT = re.compile(r"\b(line|column|file|module_path|include\w*)!|type_name|TypeId|size_of_val|#\[path|\bmod \w+;|#!\[no_(std|core)|\$crate|macro_rules! \w+ \{[^}]*\bmod\b")
NAMED = ("struct", "enum", "trait", "type")
SHARED_OPTIONS = ["--edition", "2021"]
RUSTC = ["rustc", "-A", "warnings", "-A", "arithmetic_overflow", "-A", "unconditional_panic"]
# With -O rustc takes small fns of a crate over into the one that calls them, which then decides about their checks. We do that
# for `#[inline]` and generic ones only. This is rustc without it.
RUSTC_KEEPS = ["env", "RUSTC_BOOTSTRAP=1", *RUSTC, "-Zcross-crate-inline-threshold=never"]
# Those that cargo gives to dependencies and to a program. A crate without the checks may do something else than the
# program in one piece, with rustc too: what differs is asked of rustc with the same levels.
LEVELS = [[], [], ["-O", "-C", "debug-assertions=on"], ["-O"]]
MACRO_CRATE_SUFFIX = {"darwin": ".dylib"}.get(sys.platform, ".so")

HELPERS = """
pub struct FzRef<'a, T: ?Sized>(pub &'a T);
impl<'a, T: ?Sized> std::ops::Deref for FzRef<'a, T> { type Target = T; fn deref(&self) -> &T { self.0 } }
#[macro_export] macro_rules! fz_same { ($e:expr) => { $e } }
#[macro_export] macro_rules! fz_again { ($e:expr) => { $crate::fz_same!($e) } }
pub trait FzCount { const FIELDS: usize; fn fz_fields(&self) -> usize { Self::FIELDS } }
"""

MACRO_CRATE = """
extern crate proc_macro;
use proc_macro::{TokenStream, TokenTree};
/// `impl FzCount`, for a type without parameters.
#[proc_macro_derive(FzCount, attributes(fz))]
pub fn count(item: TokenStream) -> TokenStream {
    let mut tokens = item.into_iter().skip_while(|t| !matches!(t.to_string().as_str(), "struct" | "enum"));
    tokens.next();
    let name = tokens.next().unwrap();
    let fields = tokens.filter(|t| matches!(t, TokenTree::Group(_))).count();
    format!("impl ::fz_helpers::FzCount for {name} {{ const FIELDS: usize = {fields}; }}").parse().unwrap()
}
#[proc_macro_attribute]
pub fn fz_item(_: TokenStream, item: TokenStream) -> TokenStream { item }
#[proc_macro]
pub fn fz_tokens(tokens: TokenStream) -> TokenStream { tokens.into_iter().collect() }
"""


# What the splitter of filefuzz.py ends with when a program has more than it can read.
UNREADABLE = (ValueError, IndexError, KeyError, TypeError, StopIteration)
CHECK = "check"  # the directory for a rustc that makes no code


class Crate:
    def __init__(self, name, text, uses):
        self.name, self.text, self.uses = name, text, uses


# ---- which items go together

def idents(toks, a, e):
    return {toks.t[q] for q in range(a, e) if toks.k[q] == "i"}


def header_names(toks, item):
    """The names in `impl .. {`, before the body."""
    return idents(toks, item.i, item.body or item.e)


class Program:
    """The root items of a program: what each defines, and which others it needs."""
    def __init__(self, text):
        self.toks = Toks(text)
        self.items = items(self.toks, 0, len(self.toks.t))
        self.start = self.toks.at[self.items[0].a]
        self.owner = {}
        self.types = set()
        for i, item in enumerate(self.items):
            for name in self.names(item):
                self.owner.setdefault(name, []).append(i)
            if item.kw in NAMED:
                self.types.add(item.name)
        self.needs = [self.needed(i) for i in range(len(self.items))]

    def names(self, item):
        if item.kw in ("use", "impl", "call"):
            return []
        if item.kw == "extern" and item.body:
            return [x.name for x in items(self.toks, item.body + 1, self.toks.mate[item.body]) if x.name]
        return [item.name] if item.name and item.name != "_" else []

    def needed(self, i):
        item = self.items[i]
        return {j for name in idents(self.toks, item.a, item.e) for j in self.owner.get(name, ()) if j != i}

    def closed(self, chosen):
        """`chosen` with all that they need, and with the impls that have to be where their types are."""
        chosen, todo = set(), list(chosen)
        while todo:
            i = todo.pop()
            if i not in chosen:
                chosen.add(i)
                todo.extend(self.needs[i])
            if not todo:
                todo = [j for j in self.bound_impls(chosen) if j not in chosen]
        return chosen

    def bound_impls(self, chosen):
        here = {name for i in chosen for name in self.names(self.items[i])}
        for j, item in enumerate(self.items):
            if item.kw == "impl":
                local = header_names(self.toks, item) & self.types
                if local and local <= here:
                    yield j

    def choose(self, rng):
        """Items for a library: about as many as `share` says, never `main`."""
        movable = [i for i, x in enumerate(self.items) if x.kw not in ("use", "call") and x.name != "main"]
        share = rng.choice([0.1, 0.3, 0.6, 1])
        chosen = set()
        for i in rng.sample(movable, len(movable)):
            if len(chosen) >= share * len(movable):
                break
            more = self.closed(chosen | {i})
            if not any(self.items[j].name == "main" or self.items[j].kw == "call" for j in more):
                chosen = more
        return chosen


# ---- the text of a library

def published(program, chosen, rng):
    """Edits that make the chosen items `pub`, with their fields and fns."""
    toks, edits = program.toks, []
    filefuzz.widen(toks, [program.items[i] for i in chosen], edits)
    edits = [(a, b, new.replace("pub(super)", "pub")) for a, b, new in edits]
    for i in chosen:
        item = program.items[i]
        for q in range(item.a, item.e):
            if toks.t[q] == "pub" and vis(toks, q) > q + 1:
                edits.append((toks.at[q], toks.end(vis(toks, q) - 1), "pub"))
        at = toks.at[item.a]
        if item.kw in MACROS:
            edits.append((at, at, "#[macro_export] "))
        elif item.kw == "fn" and rng.random() < 0.4:
            edits.append((at, at, rng.choice(["#[inline] ", "#[inline(always)] ", "#[inline(never)] "])))
    return edits


def transcribers(toks, item):
    """The token ranges of what a macro writes: `(..) => {these};`"""
    q = next(q for q in range(item.i + 3, item.e) if toks.t[q] in "([{")
    end = toks.mate[q]
    q += 1
    while q < end and toks.t[toks.mate[q] + 1] == "=>":
        q = toks.mate[q] + 2
        yield q + 1, toks.mate[q]
        q = toks.mate[q] + 1
        if q < end and toks.t[q] == ";":
            q += 1


def named_by_crate(program, chosen):
    """Edits that put `$crate::` before names of the library in what its macros write."""
    toks = program.toks
    here = {name for i in chosen for name in program.names(program.items[i])}
    for i in chosen:
        if program.items[i].kw != "macro_rules":
            continue
        for a, e in transcribers(toks, program.items[i]):
            for q in range(a, e):
                before, after = toks.t[q - 1], toks.t[q + 1]
                if toks.t[q] in here and before not in (".", "::", "$", "fn", "let", "mut", "as") and after not in (":", "=>", "@"):
                    yield toks.at[q], toks.at[q], "$crate::"


def imports(program, names):
    """The `use` items that name nothing of the program but `names`."""
    toks, out = program.toks, []
    for item in program.items:
        if item.kw == "use" and not (idents(toks, item.i, item.e) & set(program.owner)) - names:
            out.append(toks.text[toks.at[item.a]:toks.end(item.e - 1)])
    return out


def inner_attributes(program):
    return program.toks.text[:program.start]


def cut(program, chosen, rng):
    """The text of the library with the chosen items, and that of what is left."""
    toks = program.toks
    edits = published(program, chosen, rng)
    if rng.random() < 0.5:
        edits += list(named_by_crate(program, chosen))
    names = {name for i in chosen for name in program.names(program.items[i])}
    moved, removed = [], []
    for i in sorted(chosen):
        a, e = toks.at[program.items[i].a], toks.end(program.items[i].e - 1)
        own = [(x - a, y - a, new) for x, y, new in edits if a <= x <= e]
        moved.append(edit(toks.text[a:e], own))
        removed.append((a, e, ""))
    library = "\n".join([inner_attributes(program), *imports(program, names), *moved])
    return library, edit(toks.text, removed)


def with_imports(text, crates, rng):
    """Everything of `crates` is in scope at the root of `text`, as it was before."""
    toks = Toks(text)
    first = items(toks, 0, len(toks.t))
    at = toks.at[first[0].a] if first else len(text)
    lines = []
    for name in crates:
        lines.append(f"#[macro_use] extern crate {name};" if rng.random() < 0.3 else "")
        lines.append(f"#[allow(unused_imports)] {rng.choice(['', 'pub '])}use {name}::*;")
    return text[:at] + "\n".join(lines) + "\n" + text[at:]


def split(text, rng):
    """The crates of a random split, the program last; None if nothing can move."""
    program = Program(text)
    chosen = program.choose(rng)
    if not chosen:
        return None
    library, rest = cut(program, chosen, rng)
    crates = [Crate("fz_one", library, [])]
    if rng.random() < 0.4:
        # The second is between the two, or below the first, which hands it on.
        below = rng.random() < 0.5
        program = Program(library if below else rest)
        chosen = program.choose(rng)
        if chosen and below:
            lower, upper = cut(program, chosen, rng)
            crates = [Crate("fz_two", lower, []), Crate("fz_one", with_imports(upper, ["fz_two"], rng).replace("use fz_two::*", "pub use fz_two::*").replace("pub pub", "pub"), ["fz_two"])]
        elif chosen:
            middle, rest = cut(program, chosen, rng)
            crates.append(Crate("fz_two", with_imports(middle, ["fz_one"], rng), ["fz_one"]))
    uses = [c.name for c in crates]
    direct = ["fz_one"] if crates[0].name == "fz_two" else uses
    crates.append(Crate("main", with_imports(rest, direct, rng), uses))
    return crates


# ---- changes at the border

def bodies(toks):
    """The token ranges of the bodies of fns, outside macros: what is in the brackets of a macro may be no expression."""
    ranges = []
    for a, e, found, _ in filefuzz.levels(toks):
        ranges += [(x.body + 1, toks.mate[x.body]) for x in found if x.kw == "fn" and x.body]
        for x in found:
            if x.kw == "impl":
                ranges += [(y.body + 1, toks.mate[y.body]) for y in items(toks, x.body + 1, toks.mate[x.body]) if y.kw == "fn" and y.body]
    return ranges


def outside_macros(toks, a, e):
    q = a
    while q < e:
        if toks.t[q] == "!" and toks.k[q - 1] == "i" and toks.t[q + 1] in ("(", "[", "{"):
            q = toks.mate[q + 1]
        else:
            yield q
        q += 1


def arguments(toks, q):
    """The token ranges of the arguments in the brackets at `q`."""
    a, end, i = q + 1, toks.mate[q], q + 1
    while i < end:
        if toks.t[i] in ("|", "<", "||"):
            return  # a closure or generics: commas may be theirs
        if toks.t[i] == ",":
            yield a, i
            a = i + 1
        i = toks.mate.get(i, i) + 1
    if a < end:
        yield a, end


def places(toks):
    """Where the program can be changed: (kind, first byte, last byte)."""
    for a, e in bodies(toks):
        for q in outside_macros(toks, a, e):
            word, after = toks.k[q] == "i", toks.t[q + 1]
            if word and after == "(" and toks.t[q] not in ("if", "match", "while", "in", "return", "fn", "let", "for"):
                for x, y in arguments(toks, q + 1):
                    yield "argument", toks.at[x], toks.end(y - 1)
            if word and after == "." and toks.t[q + 3] == "(" and toks.t[q - 1] not in (".", "::", "&"):
                yield "receiver", toks.at[q], toks.end(q)
            if toks.t[q] == "let" and toks.t[q + 2] == "=" and toks.t[q + 3] not in ("&", "[", "|", "||", "move"):
                end = next((r for r in outside_macros(toks, q + 3, e) if toks.t[r] in (";", "{", "else")), None)
                if end and toks.t[end] == ";":
                    yield "let", toks.at[q + 3], toks.end(end - 1)


FORMS = {
    "argument": ["fz_helpers::fz_same!({})", "fz_helpers::fz_again!({})", "fz_helpers::fz_same!{{ {} }}"],
    "receiver": ["fz_helpers::FzRef(&{})", "(*fz_helpers::FzRef(&{}))"],
    "let": ["(|fz_x| fz_x)({})", "{{ let fz_f = |fz_x| fz_x; fz_f({}) }}"],
}
MACRO_CRATE_FORMS = {"argument": ["fz_macros::fz_tokens!({})"], "receiver": FORMS["receiver"], "let": ["fz_macros::fz_tokens!({})"]}


def has_suffix(text):
    """Is there a literal like "a"b, which only macros may see?"""
    toks = Toks(text)
    ends = {toks.end(i) for i, t in enumerate(toks.t) if t[-1:] in ("'", '"', "#") and len(t) > 1}
    return any(toks.k[i] == "i" and toks.at[i] in ends for i in range(len(toks.t)))


def change(text, rng, macros, last):
    """Changes a few places of a crate that make no difference. `last`: it is the program."""
    toks = Toks(text)
    found = list(places(toks))
    edits, free = [], 0
    for kind, a, e in sorted(rng.sample(found, min(len(found), rng.randrange(1, 5))), key=lambda x: x[1]):
        if a >= free:
            # Known gaps: what `fz_tokens!` makes in a generic fn is not in the library's file, and it cannot give "a"b back.
            tokens = macros and last and rng.random() < 0.6 and not has_suffix(text[a:e])
            forms = MACRO_CRATE_FORMS if tokens else FORMS
            form = rng.choice(forms[kind])
            edits.append((a, e, form.format(text[a:e])))
            free = e
    if macros:
        edits += macro_attributes(toks, rng)
    return edit(text, edits)


def macro_attributes(toks, rng):
    for item in items(toks, 0, len(toks.t)):
        at = toks.at[item.a]
        if item.kw in ("struct", "enum") and toks.t[item.i + 2] in ("{", "(", ";") and rng.random() < 0.5:
            yield at, at, "#[derive(fz_macros::FzCount)] "
        elif item.kw in ("fn", "impl", "trait", "struct", "enum") and item.name != "main" and rng.random() < 0.2:
            yield at, at, "#[fz_macros::fz_item] "


def changed(crates, rng):
    """The same crates with changes, behind the libraries that these need."""
    macros = rng.random() < 0.2
    helpers = [Crate("fz_helpers", HELPERS, [])] + ([Crate("fz_macros", MACRO_CRATE, [])] if macros else [])
    names = [c.name for c in helpers]
    return helpers + [Crate(c.name, change(c.text, rng, macros, c.name == "main"), names + c.uses) for c in crates]


# ---- making and running them

def run(command, directory, seconds):
    try:
        done = subprocess.run(command, cwd=directory, stdin=subprocess.DEVNULL, capture_output=True, timeout=seconds)
    except subprocess.TimeoutExpired:
        return "timeout", b"", ""
    return done.returncode, done.stdout, done.stderr.decode(errors="replace")


def file_of(name, out):
    suffix = MACRO_CRATE_SUFFIX if name == "fz_macros" else ".rmeta" if out == CHECK else ".rlib"
    return f"{out}/lib{name}{suffix}"


def command_for(crate, out):
    """What both compilers understand, as cargo says it. The files that are made go to `out`."""
    command = [*SHARED_OPTIONS, "--crate-name", crate.name, f"{crate.name}.rs", "-L", f"dependency={out}"]
    for name in crate.uses:
        command += ["--extern", f"{name}={file_of(name, out)}"]
    if crate.name == "main":
        return command + ["-o", f"{out}/main"]
    kind = "proc-macro" if crate.name == "fz_macros" else "lib"
    return command + ["--crate-type", kind, "-o", file_of(crate.name, out)]


class Failed(Exception):
    """A compiler that rejected a crate: what it was, its status and its first error."""
    def __init__(self, crate, status, stderr):
        lines = [x for x in stderr.splitlines() if "error" in x or "panicked" in x]
        super().__init__(f"{crate}.rs: status {status}: {lines[0] if lines else stderr[:100]}")
        self.status = status


class Fuzzer:
    def __init__(self, args):
        self.args = args
        self.target = ["--target", args.target] if args.target else []
        self.log = threading.Lock()

    def compile(self, compiler, crates, directory, out, options):
        os.makedirs(f"{directory}/{out}", exist_ok=True)
        for crate in crates:
            target = [] if crate.name == "fz_macros" else self.target
            command = [*compiler, *options(crate), *target, *command_for(crate, out)]
            with open(f"{directory}/commands", "a") as f:
                f.write(shlex.join(command) + "\n")
            status, _, stderr = run(command, directory, 60)
            if status != 0:
                raise Failed(crate.name, status, stderr)

    def output(self, directory, out):
        program = f"{out}/main"
        wasm = "wasm" in (self.args.target or "")
        status, stdout, _ = run(["wasmtime", "run", program] if wasm else ["./" + program], directory, 20)
        # A panic; without unwinding it is an abort.
        return 101 if status in (-6, 134) else status, stdout

    def make(self, crates, directory, out, rng, levels):
        ours = lambda crate: ["--std", "real", "-j", rng.choice(["1", "8"]), *levels[crate.name]]
        self.compile([self.args.cc], crates, directory, out, ours)
        return self.output(directory, out)

    def rustc_accepts(self, crates, directory):
        """As fast as it goes: rustc makes no code but for macro crates. Returns why it rejects them, or None."""
        metadata = lambda crate: [] if crate.name == "fz_macros" else ["--emit", "metadata"]
        try:
            self.compile(RUSTC, crates, directory, CHECK, metadata)
        except Failed as e:
            return str(e)
        return None

    def rustc_output(self, crates, directory, levels, compiler=RUSTC, out="rustc"):
        try:
            self.compile(compiler, crates, directory, out, lambda crate: levels[crate.name])
        except Failed as e:
            return str(e)
        return self.output(directory, out)

    def one(self, seed):
        """(result, what is to be said, was it changed)"""
        rng = random.Random(seed * 7919)
        source = rng.choice(self.args.files)
        with open(source, encoding="utf8", errors="replace") as f:
            text = f.read().replace("\r\n", "\n")
        directory = f"{self.args.tmp}/c{seed}"
        shutil.rmtree(directory, ignore_errors=True)
        os.makedirs(directory)
        result, note = self.judge(text, directory, rng)
        if result == "FAIL":
            note = f"{seed} FAIL {os.path.relpath(source, ROOT)}: {note}"
        elif not self.args.keep:
            shutil.rmtree(directory, ignore_errors=True)
        return result, note

    def judge(self, text, directory, rng):
        try:
            want = self.whole(text, directory, rng)
        except Failed as e:
            return "not usable", str(e)
        if want[0] not in (0, 101):
            return "not usable", f"status {want[0]}"
        try:
            crates = plain = split(text, rng)
            if plain and rng.random() < 0.7:
                crates = changed(plain, rng)
        except UNREADABLE as e:
            return "not usable", f"the splitter: {e!r}"
        if not plain:
            return "nothing to move", ""
        self.write(crates, directory)
        why = self.rustc_accepts(crates, directory)
        if why and crates is not plain:
            crates = plain
            self.write(crates, directory)
            why = self.rustc_accepts(crates, directory)
        return self.compare(crates, directory, rng, want, why)

    def whole(self, text, directory, rng):
        whole = [Crate("main", text, [])]
        self.write(whole, directory)
        return self.make(whole, directory, "whole", rng, any_levels(whole, rng))

    def write(self, crates, directory):
        for crate in crates:
            with open(f"{directory}/{crate.name}.rs", "w") as f:
                f.write(crate.text)

    def compare(self, crates, directory, rng, want, why):
        levels = any_levels(crates, rng)
        try:
            got = self.make(crates, directory, "split", rng, levels)
        except Failed as e:
            # Exit 1 is an error in the program. All else is a crash.
            if why and e.status == 1:
                return "invalid", why
            return "FAIL", str(e)
        if why:
            return "invalid", why
        if got == want:
            return "ok changed" if crates[0].name == "fz_helpers" else "ok", ""
        rustc = self.rustc_output(crates, directory, levels)
        # The libc of rustc for WASI keeps what `putchar` writes, and an abort loses it.
        lost = "wasm" in (self.args.target or "") and rustc[0] == got[0] == 101 and got[1].startswith(rustc[1])
        if lost or got in (rustc, self.rustc_output(crates, directory, levels, RUSTC_KEEPS, "rustc_keeps")):
            return "rustc differs too", f"{want} {rustc}"
        return "FAIL", f"one file: {want[0]} {want[1][:60]}, split: {got[0]} {got[1][:60]}, rustc's: {str(rustc)[:80]}"


def any_levels(crates, rng):
    return {crate.name: rng.choice(LEVELS) for crate in crates}


def programs():
    files = (f for d in DIRECTORIES for f in glob.glob(f"{ROOT}/tests/{d}/*.rs"))
    return sorted(f for f in files if not os.path.dirname(f).endswith("_err"))


def fit(path):
    """Is it a program of one file in this edition, without options of its own?"""
    with open(path, encoding="utf8", errors="replace") as f:
        text = f.read()
    if UNFIT.search(text) or re.search(r"^// (flags|edition|args)", text, re.M) or not re.search(r"\bfn main\(\)", text):
        return False
    try:
        return len(Program(text).items) > 2
    except UNREADABLE:
        return False


def report(results, verbose):
    counts = collections.Counter(result for result, _ in results)
    if verbose:
        reasons = collections.Counter(re.sub(r"`[^`]*`", "`..`", f"{result}: {note}")[:120] for result, note in results if result in ("invalid", "not usable"))
        for reason, n in reasons.most_common(25):
            print(f"{n:5} {reason}")
    accepted = counts["ok"] + counts["ok changed"] + counts["FAIL"] + counts["rustc differs too"]
    print(f"splits accepted by rustc: {accepted} of {accepted + counts['invalid']}")
    print(dict(counts))
    if not counts["ok"] + counts["ok changed"]:
        print("nothing was compared")
        return 1
    return counts["FAIL"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cc", required=True)
    parser.add_argument("-n", type=int, default=100)
    parser.add_argument("-s", type=int, default=1)
    parser.add_argument("-j", type=int, default=3)
    parser.add_argument("--target")
    parser.add_argument("--tmp")
    parser.add_argument("--keep", action="store_true")
    parser.add_argument("-v", action="store_true")
    parser.add_argument("--of", type=lambda x: x.split(","), help="programs that these fuzzers make instead: " + ",".join(made.MAKERS))
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    os.environ["RUSTC_BOOTSTRAP"] = "1"
    args.cc = os.path.abspath(args.cc)
    own_directory = not args.tmp
    args.tmp = os.path.abspath(args.tmp or tempfile.mkdtemp(prefix="cratefuzz-"))
    os.makedirs(args.tmp, exist_ok=True)
    args.files = [f for f in (args.files or (made.files(args.of, args.s, args.tmp) if args.of else programs())) if fit(f)]
    print(len(args.files), "programs", flush=True)
    fuzzer, results = Fuzzer(args), []
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for result, note in pool.map(fuzzer.one, range(args.s, args.s + args.n)):
            results.append((result, note))
            if result == "FAIL":
                print(note[:400], flush=True)
    failed = report(results, args.v)
    if own_directory and not failed and not args.keep:
        shutil.rmtree(args.tmp, ignore_errors=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
