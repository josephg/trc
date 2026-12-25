#!/usr/bin/env python3
"""Values that come from several places, some of a type that is known only later, compared with rustc.

    tools/armfuzz.py COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS] [--flags "OPTIONS"] [--show SEED]

Arms of `if`, `match` and `if let`, values of `break` from loops and labelled blocks, the binding of `let .. else`,
nested in one another. A leaf is a literal, or a call of a generic fn whose result type only the place of the value
tells; an arm may also leave the fn, with `return`, `?`, `break` or `continue`. Programs that rustc rejects do not count.
"""
import argparse
import collections
import concurrent.futures
import os
import random
import resource
import subprocess
import sys
import tempfile
import rustversion  # rustc of the version that we follow

HEAD = """#![allow(warnings)]
use std::fmt::Debug;
trait Make: Sized + Debug { fn make(n: u32) -> Self; }
fn open<T: Make>(n: u32) -> T { T::make(n) }
fn some<T: Make>(n: u32) -> Option<T> { if n % 3 == 0 { None } else { Some(T::make(n)) } }
fn good<T: Make>(n: u32) -> Result<T, u32> { if n % 4 == 0 { Err(n) } else { Ok(T::make(n)) } }
#[derive(Debug)] struct Large { a: u64, b: String, c: [u16; 5] }
"""

# type, how `make` makes it from `n`, a literal
TYPES = [
    ("isize", "-(n as isize) - 3", "7"),
    ("u8", "(n % 200) as u8 + 50", "9"),
    ("u128", "(n as u128) << 70 | 5", "11"),
    ("f64", "n as f64 + 0.5", "2.25"),
    ("bool", "n % 2 == 0", "true"),
    ("char", "(b'a' + (n % 26) as u8) as char", "'z'"),
    ("&'static str", "[\"no\", \"yes\", \"other\"][n as usize % 3]", "\"text\""),
    ("String", "format!(\"made {n}\")", "String::from(\"own\")"),
    ("(u8, u32)", "(n as u8, n * 1000)", "(1, 2)"),
    ("[u8; 3]", "[n as u8, 1, 2]", "[4, 5, 6]"),
    ("Option<u32>", "(n % 2 == 0).then_some(n)", "Some(8)"),
    ("Box<i32>", "Box::new(n as i32)", "Box::new(-1)"),
    ("()", "()", "()"),
    ("Large", "Large { a: n as u64, b: n.to_string(), c: [n as u16; 5] }", "Large { a: 1, b: String::new(), c: [2; 5] }"),
]


class Maker:
    """Expressions for one fn `fn NAME(n: u32) -> Result<TYPE, u32>`."""

    def __init__(self, rand, literal):
        self.rand, self.literal, self.names = rand, literal, 0

    def name(self, letter):
        self.names += 1
        return f"{letter}{self.names}"

    def number(self):
        return f"n + {self.rand.randrange(9)}"

    def condition(self):
        return f"({self.number()}) % {self.rand.choice([2, 3, 5])} == {self.rand.randrange(2)}"

    def leaf(self):
        return self.rand.choice([self.literal, f"open({self.number()})", f"good({self.number()})?", self.literal])

    def leaves(self, targets):
        """An arm that has no value: it goes to one of `targets`, or out of the fn."""
        ways = ["return Err(77)", f"return Ok({self.leaf()})", "return good(n)"]
        ways += [f"break {label} ({self.leaf()})" for label in targets] * 2
        return self.rand.choice(ways)

    def arm(self, depth, targets):
        if self.rand.random() < 0.15:
            return self.leaves(targets)
        return self.value(depth - 1, targets)

    def value(self, depth, targets=()):
        if depth <= 0 or self.rand.random() < 0.1:
            return self.leaf()
        kinds = [self.if_else, self.match_number, self.match_open, self.if_let, self.loop, self.labelled, self.let_else, self.block]
        return self.rand.choice(kinds)(depth, targets)

    def if_else(self, depth, targets):
        middle = f"else if {self.condition()} {{ {self.arm(depth, targets)} }} " if self.rand.random() < 0.3 else ""
        return f"if {self.condition()} {{ {self.arm(depth, targets)} }} {middle}else {{ {self.arm(depth, targets)} }}"

    def match_number(self, depth, targets):
        arms = "".join(f"{i} => {{ {self.arm(depth, targets)} }} " for i in range(self.rand.randint(1, 3)))
        return f"match ({self.number()}) % 4 {{ {arms}_ => {{ {self.arm(depth, targets)} }} }}"

    def match_open(self, depth, targets):
        x = self.name("x")
        call, one, other = self.rand.choice([("some", f"Some({x})", "None"), ("good", f"Ok({x})", "Err(_)")])
        arms = [f"{one} => {x}", f"{other} => {{ {self.arm(depth, targets)} }}"]
        self.rand.shuffle(arms)
        return f"match {call}({self.number()}) {{ {', '.join(arms)} }}"

    def if_let(self, depth, targets):
        x = self.name("x")
        return f"if let Some({x}) = some({self.number()}) {{ {x} }} else {{ {self.arm(depth, targets)} }}"

    def loop(self, depth, targets):
        i, label = self.name("i"), "'" + self.name("l")
        inner = (*targets, label)
        first = f"if {i} == 1 && {self.condition()} {{ break ({self.arm(depth, targets)}); }}"
        second = f"if {i} == 2 {{ break {label} ({self.value(depth - 1, inner)}); }}"
        return f"{{ let mut {i} = 0; {label}: loop {{ {i} += 1; {first} {second} if {i} > 2 {{ break {self.leaf()}; }} }} }}"

    def labelled(self, depth, targets):
        label = "'" + self.name("b")
        inner = (*targets, label)
        return f"{label}: {{ if {self.condition()} {{ break {label} ({self.arm(depth, targets)}); }} {self.value(depth - 1, inner)} }}"

    def let_else(self, depth, targets):
        x = self.name("x")
        return f"{{ let Some({x}) = some({self.number()}) else {{ {self.leaves(targets)} }}; {x} }}"

    def block(self, depth, targets):
        v = self.name("v")
        return f"{{ let {v} = {self.value(depth - 1, targets)}; {v} }}"


def use(rand, value, type_name):
    """The body of a fn whose result has the value, which goes there in one of several ways."""
    return rand.choice([
        f"let v = {value}; Ok(v)",
        f"let v; v = {value}; Ok(v)",
        f"let v: {type_name} = {value}; Ok(v)",
        f"let v = ({value}, 5u8); Ok(v.0)",
        f"Ok({value})",
        f"let f = || {{ let v = {value}; Ok(v) }}; f()",
    ])


def program(seed):
    rand = random.Random(seed)
    parts = [HEAD]
    parts += [f"impl Make for {name} {{ fn make(n: u32) -> Self {{ {made} }} }}" for name, made, _ in TYPES]
    calls = []
    for i in range(12):
        type_name, _, literal = rand.choice(TYPES)
        body = use(rand, Maker(rand, literal).value(rand.randint(2, 3)), type_name)
        parts.append(f"fn f{i}(n: u32) -> Result<{type_name}, u32> {{ {body} }}")
        calls.append(f'println!("{i} {{n}} {{:?}}", f{i}(n));')
    parts.append(f"fn main() {{ for n in 0..12 {{ {' '.join(calls)} }} }}")
    return "\n".join(parts) + "\n"


def limits():
    resource.setrlimit(resource.RLIMIT_CPU, (20, 20))


def run(command):
    try:
        done = subprocess.run(command, capture_output=True, timeout=60, preexec_fn=limits)
        return done.returncode, done.stdout, done.stderr.decode(errors="replace")
    except subprocess.TimeoutExpired:
        return "timeout", b"", ""


def first_error(text):
    return next((line for line in text.splitlines() if "error" in line), text[:200])


def compare(compiler, flags, seed):
    with tempfile.TemporaryDirectory() as folder:
        source, theirs, ours = (os.path.join(folder, name) for name in ("p.rs", "theirs", "ours"))
        with open(source, "w") as file:
            file.write(program(seed))
        code, _, said = run(["rustc", "--edition", "2021", source, "-o", theirs])
        if code != 0:
            return seed, "invalid", first_error(said)
        code, _, said = run([compiler, "--edition", "2021", *flags, source, "-o", ours])
        if code != 0:
            return seed, "rejected", first_error(said)
        expected, got = run([theirs])[:2], run([ours])[:2]
        if expected == got:
            return seed, "same", ""
        lines = zip(expected[1].decode().splitlines(), got[1].decode(errors="replace").splitlines())
        return seed, "DIFFERENT", next((f"{a} / {b}" for a, b in lines if a != b), f"{expected[0]} / {got[0]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("-n", type=int, default=100)
    parser.add_argument("-s", type=int, default=0)
    parser.add_argument("-j", type=int, default=4)
    parser.add_argument("--flags", default="")
    parser.add_argument("--show", type=int)
    parser.add_argument("--why-invalid", action="store_true")
    args = parser.parse_args()
    if args.show is not None:
        print(program(args.show))
        return
    compiler, flags, count = os.path.abspath(args.compiler), args.flags.split(), collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for seed, verdict, said in pool.map(lambda s: compare(compiler, flags, s), range(args.s, args.s + args.n)):
            count[verdict] += 1
            if verdict in ("rejected", "DIFFERENT") or verdict == "invalid" and args.why_invalid:
                print(f"seed {seed}: {verdict} {said}"[:300])
    print(dict(count))
    sys.exit(bool(count["rejected"] + count["DIFFERENT"]) or not count["same"])


main()
