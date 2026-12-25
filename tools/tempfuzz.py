#!/usr/bin/env python3
"""How long temporaries live, compared with rustc: each says when it is dropped.

    tools/tempfuzz.py COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS] [--flags "OPTIONS"] [--show SEED]

A program has one fn a line, each with a value that borrows temporaries, nested and spelled in many ways (a path that
begins with `::`, a name imported with `as`, `r#`, macros), in one of many places: `let`, `let _`, `let ref`, `match` ..
What rustc rejects in a program is left out, line by line. Even seeds are of edition 2021, odd ones of 2024.
"""
import argparse
import collections
import concurrent.futures
import os
import random
import re
import resource
import subprocess
import sys
import tempfile
import rustversion  # rustc of the version that we follow

HEAD = """#![allow(warnings)]
use std::{pin::{self, pin, pin as pn}, format_args as fa};
#[derive(Debug)] struct R(u32);
impl Drop for R { fn drop(&mut self) { print!("{} ", self.0); } }
impl R { fn me(&self) -> &R { self } }
mod m { #[derive(Debug)] pub struct S<T> { pub a: T, pub b: u8 } #[derive(Debug)] pub struct T<X>(pub X, pub u8); #[derive(Debug)] pub enum E<T> { A(T), B { x: T } } }
use m::{E, S, T, T as TT, E::A as AA};
type AE<X> = E<X>; type AS<X> = S<X>;
fn id<X>(x: X) -> X { x }
fn yes() -> bool { std::env::args().count() > 0 }
macro_rules! ex { ($e:expr) => { $e } }
macro_rules! tt { ($($t:tt)*) => { $($t)* } }
macro_rules! call { ($p:path, $e:expr) => { $p($e, 1) } }
macro_rules! own { ($e:expr) => { $crate::m::T($e, 1) } }
"""

# `#` is the number of a temporary, `@` a value inside.
BORROWS = ["&@", "&@", "&@", "&mut @", "&(@, 1).0", "&[@][0]", "&raw const @", "&S { a: @, b: 1 }.a", "&(@)", "&{ @ }", "&*&@"]
MACROS = ["pin!(@)", "pn!(@)", "pin::pin!(@)", "std::pin::pin!(@)", "::std::pin::pin!(@)", "::core::pin::r#pin!(@)",
          'format_args!("{:?}", @)', 'fa!("{:?}", @)', '::std::format_args!("{:?}", @)', "ex!(@)", "tt!(@)", "own!(@)", "call!(m::T, @)"]
MAKERS = ["Some(@)", "Option::Some(@)", "::std::option::Option::Some(@)", "Option::<_>::Some(@)", "<Option<_>>::Some(@)", "r#Some(@)",
          "T(@, 1)", "TT(@, 1)", "crate::m::T(@, 1)", "m::T::<_>(@, 1)", "E::A(@)", "AA(@)", "AE::A(@)", "<m::E<_>>::A(@)",
          "S { a: @, b: 1 }", "AS { a: @, b: 1 }", "::std::option::Option::Some { 0: @ }", "E::B { x: @ }", "(@, 1)", "(1, @)", "[@]", "[@; 1]", "(@)", "id(@)"]
FLOW = ["{ @ }", "unsafe { @ }", "{ let z = R(#); @ }", "if yes() { @ } else { @ }", "if !yes() { @ } else { @ }", "match 1 { 1 => @, _ => @ }", "match R(#) { _ => @ }",
        "'a: { @ }", "'a: { if yes() { break 'a @; } @ }", "loop { break @; }", "if let Some(_) = Some(&R(#)) { @ } else { @ }", "(|| 1, @).1"]
PLACES = ["let x = @;", "let x = @;", "let _ = @;", "let ref x = @;", "let x: &_ = &@;", "let (x, _) = (@, 1);", "let x; x = @;", "let Some(x) = Some(@) else { return };",
          "match @ { _ => print!(\"arm \") }", "match @ { x => print!(\"arm \") }", "if let Some(x) = Some(@) { print!(\"then \"); }", "id(@);", "let x = { print!(\"in \"); @ };", "let (ref x, _) = (@, 1);"]


def value(rand, depth):
    """An expression with `#` for the numbers."""
    if depth <= 0:
        return rand.choice(["R(#)", "&R(#)", "&R(#)", "R(#).me()", "&R(#).0"])
    form = rand.choice(rand.choice([BORROWS, BORROWS, MACROS, MAKERS, MAKERS, FLOW]))
    # The arms of an `if` have one type, so all are the same but for the numbers.
    return form.replace("@", value(rand, depth - 1))


def numbered(text):
    count = 0

    def number(_):
        nonlocal count
        count += 1
        return str(count)

    return re.sub("#", number, text)


def program(seed):
    """The lines, one for each fn."""
    rand = random.Random(seed)
    lines = []
    for i in range(40):
        body = rand.choice(PLACES).replace("@", value(rand, rand.randint(0, 3)))
        lines.append(f"fn f{i}() {{ print!(\"f{i}: \"); {numbered(body)} print!(\"end \"); }}")
    return lines


def text_of(lines):
    calls = " ".join(f"{re.match(r'fn (f[0-9]+)', line)[1]}(); println!();" for line in lines)
    return HEAD + "\n".join(lines) + f"\nfn main() {{ {calls} }}\n"


def limits():
    resource.setrlimit(resource.RLIMIT_CPU, (20, 20))


def run(command):
    try:
        done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=60, preexec_fn=limits)
        return done.returncode, done.stdout, done.stderr
    except subprocess.TimeoutExpired:
        return "timeout", "", ""


def write(path, text):
    with open(path, "w") as file:
        file.write(text)


def valid_lines(lines, options, source, binary):
    """The lines that rustc accepts; `binary` is the program of these."""
    first = HEAD.count("\n") + 1
    for _ in range(6):
        write(source, text_of(lines))
        code, _, said = run(["rustc", *options, source, "-o", binary])
        if code == 0:
            return lines
        bad = {int(n) - first for n in re.findall(r"^error.*\n +--> .*?:(\d+):", said, re.M)}
        lines = [line for i, line in enumerate(lines) if i not in bad]
        if not bad or not lines:
            return []
    return []


def compare(compiler, flags, seed):
    """(seed, verdict, what differs), and how many fns were compared."""
    options = ["--edition", "2024" if seed % 2 else "2021"]
    with tempfile.TemporaryDirectory() as folder:
        source, theirs, ours = (os.path.join(folder, name) for name in ("p.rs", "theirs", "ours"))
        lines = valid_lines(program(seed), options, source, theirs)
        if not lines:
            return seed, "invalid", "", 0
        code, _, said = run([compiler, *options, *flags, source, "-o", ours])
        if code != 0:
            at = re.search(r"--> .*?:(\d+):", said)
            error = next((line for line in said.splitlines() if "error" in line), said[:200])
            where = int(at[1]) - HEAD.count("\n") - 1 if at else -1
            return seed, "rejected", error + " | " + (lines[where] if 0 <= where < len(lines) else ""), len(lines)
        expected, got = run([theirs])[:2], run([ours])[:2]
        if expected == got:
            return seed, "same", "", len(lines)
        pairs = zip(expected[1].splitlines(), got[1].splitlines(), lines)
        differ = [f"{a} / {b} | {line}" for a, b, line in pairs if a != b]
        return seed, "DIFFERENT", "\n    ".join(differ) or f"{expected[0]} / {got[0]}", len(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("-n", type=int, default=100)
    parser.add_argument("-s", type=int, default=0)
    parser.add_argument("-j", type=int, default=4)
    parser.add_argument("--flags", default="")
    parser.add_argument("--show", type=int)
    args = parser.parse_args()
    if args.show is not None:
        print(text_of(program(args.show)))
        return
    compiler, flags, count, fns = os.path.abspath(args.compiler), args.flags.split(), collections.Counter(), 0
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for seed, verdict, said, compared in pool.map(lambda s: compare(compiler, flags, s), range(args.s, args.s + args.n)):
            count[verdict] += 1
            fns += compared
            if verdict in ("rejected", "DIFFERENT"):
                print(f"seed {seed}: {verdict} {said}"[:2000])
    print(fns, "fns")
    print(dict(count))
    sys.exit(bool(count["rejected"] + count["DIFFERENT"]) or not count["same"])


main()
