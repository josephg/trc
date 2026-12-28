#!/usr/bin/env python3
"""tests/full_tables.py DERUST [-j N] [NAME..]: no table of the compiler can be full without a message. `DERUST_TABLES` makes one of them small (core/src/limits.rs), and
- a first build says that there is no room, and ends with 1;
- a process that stays builds one edit after the other until the table is full, and then ends with 75: another one has to go on. All programs until then are right.
The rows of a single crate are another matter: it gets more of them when it needs them.
Nothing may take longer than SECONDS, and nothing may crash."""
import argparse
import os
import re
import subprocess
import sys
import tempfile
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import projects

SECONDS = 60
EDITS = 400  # Each uses up some of every table.
# What is said when the table is full: the names are those of limits.rs.
ROWS, PROJECT = "the program is too big: a table of the compiler is full", "the project is too big"
TABLES = {
    "rows": PROJECT, "crates": PROJECT, "impls": "too many impls", "types": "too many types", "text": "too much source text", "tokens": "too much source text",
    "made_text": "too much text", "expansions": "macro expansions take too much space", "symbols": "too many (names|literals)", "buffers": "too many pieces of machine code", "code": "too much machine code",
    **{name: ROWS for name in "tylist offs lxs shapes clos states insts kinsts objs arena calls".split()},
}
# These are used up only when programs are made in many ways, or hold what one process needs once: an edit takes nothing of them.
ONLY_FIRST = {"code"}

BASE = """use std::future::Future; pub trait Shown { const N: u32; type Of; fn shown(&self) -> u32; }
pub struct New@; pub struct Of@<T>(pub T);
impl Shown for New@ { const N: u32 = @; type Of = Of@<u8>; fn shown(&self) -> u32 { Self::N } }
impl<T: Shown> Shown for Of@<T> { const N: u32 = T::N + 1; type Of = (T, New@); fn shown(&self) -> u32 { self.0.shown() + 1 } }
impl<T: Shown> Shown for [T; @ + 1] { const N: u32 = T::N; type Of = T; fn shown(&self) -> u32 { self.len() as u32 } }
#[macro_export] macro_rules! some { ($($x:tt)*) => { [$(stringify!(made@ $x),)* concat!("of ", @, " or ", $($x),*)] } }
pub fn many@(x: u32) -> impl Fn(u32) -> u32 { let y = [x; 3]; move |z| z + y.iter().map(|a| a * 2).sum::<u32>() }
pub fn new() -> New@ { New@ }
pub fn all(x: u32) -> u32 { many@(x)(1) + Of@(New@).shown() }
pub fn dynamic@(x: Box<dyn Named@<Name = u8> + Send + Sync>) -> u8 { x.name() } pub trait Named@ { type Name; fn name(&self) -> u8; } impl Named@ for u8 { type Name = u8; fn name(&self) -> u8 { *self } }
pub async fn waits@(x: &str) -> usize { let y = String::from(x); std::future::ready(1).await; y.len() }
pub fn waited() -> usize { let mut f = std::pin::pin!(waits@("abc")); match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) { std::task::Poll::Ready(n) => n + dynamic@(Box::new(2u8)) as usize, _ => 0 } }
pub fn boxed() -> Box<dyn Fn(u32) -> String> { Box::new(|x| format!("{x} of {}", @)) }
"""
MIDDLE = """use base::*;
pub struct Mine@([u8; @ + 1]);
impl Shown for Mine@ { const N: u32 = 3; type Of = (); fn shown(&self) -> u32 { self.0.len() as u32 } }
pub fn texts() -> usize { base::some!(1 2 3).iter().map(|x| x.len()).sum() }
pub fn sum() -> u32 { Mine@([0; @ + 1]).shown() + base::new().shown() + [base::new()].len() as u32 }
"""
PROGRAM = """use base::Shown;
fn main() { let l: std::collections::BTreeMap<u32, String> = (0..3).map(|x| (x, base::boxed()(x))).collect();
    println!("{} {} {} {:?}", base::all(2), middle::sum(), middle::texts() > 0, l.values().collect::<Vec<_>>()); println!("{} {}", base::new().shown(), base::waited()); }
"""


def crates(n):
    text = lambda t: t.replace("@", str(n))
    return [("base", "lib", [], text(BASE), None), ("middle", "lib", ["base"], text(MIDDLE), None), ("says", "bin", ["base", "middle"], text(PROGRAM), None)]


def says(n):
    return f'{13 + n + 1} {n + 1 + n + 1} true ["0 of {n}", "1 of {n}", "2 of {n}"]\n{n} 5\n'


class Build:
    """A process that stays."""

    def __init__(self, derust, at, tables, threads):
        self.at = at
        (at / "plan").write_text(projects.plan(crates(0), at))
        env = {**os.environ, "DERUST_WORLD": str(at / "plan"), "DERUST_STAY": "1", "DERUST_TABLES": tables}
        self.said = open(at / "said", "w+")
        self.p = subprocess.Popen([derust, "x.rs", threads], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.said, text=True)

    def answer(self):
        """The exit code of a build, or why there is none."""
        clock = threading.Timer(SECONDS, self.p.kill)
        clock.start()
        l = self.p.stdout.readline().split()
        clock.cancel()
        return int(l[1]) if l[:1] == ["built"] else f"no answer, exit {self.p.wait()}"

    def edit(self, n):
        for c in crates(n):
            (self.at / f"{c[0]}.rs").write_text(c[3])
        self.p.stdin.write("build\n")
        self.p.stdin.flush()
        return self.answer()

    def text(self):
        return (self.at / "said").read_text()

    def end(self):
        self.p.stdin.close()
        self.p.stdout.close()
        try:
            self.p.wait(10)
        except subprocess.TimeoutExpired:
            self.p.kill()
            self.p.wait()
        self.said.close()


def wrong(text, message):
    """What is wrong with the text of a build that has found a table full."""
    if "internal compiler error" in text or "crashed" in text or "panicked" in text:
        return "crashes"
    return None if re.search(message, text) else "says nothing of a table"


def program(at, n):
    out = subprocess.run([at / "says-says"], capture_output=True, text=True, timeout=10).stdout
    return None if out == says(n) else f"the program says {out!r}, not {says(n)!r}"


def test(derust, name, threads):
    message, bad, first = TABLES[name], [], None
    # The first build: with no room, and then with more and more until it is enough.
    for n in [0, *(1 << k for k in range(33))]:
        with tempfile.TemporaryDirectory() as d:
            b = Build(derust, Path(d), f"{name}={n}", threads)
            code = b.answer()
            why = program(b.at, 0) if code == 0 else wrong(b.text(), message) if code == 1 else f"ends with {code}"
            b.end()
            if why:
                bad.append(f"{name}={n}, {threads}: {why}\n{b.text()[-600:]}")
                break
        if code == 0:
            first = n
            break
    if first == 0:
        bad.append(f"{name}: a first build does not need it, so this tests nothing")
    if bad or name in ONLY_FIRST:
        return bad
    with tempfile.TemporaryDirectory() as d:
        b = Build(derust, Path(d), f"{name}={first}", threads)
        code = b.answer()
        for n in range(1, EDITS):
            code = b.edit(n)
            if code != 0:
                break
            why = program(b.at, n)
            if why:
                bad.append(f"{name}={first}, {threads}, edit {n}: {why}")
                break
        else:
            bad.append(f"{name}={first}, {threads}: is not full after {EDITS} edits")
        if not bad:
            why = f"ends with {code}" if code != 75 else wrong(b.text(), message)
            if why:
                bad.append(f"{name}={first}, {threads}, edit {n}: {why}\n{b.text()[-600:]}")
        b.end()
    if not bad:
        print(f"{name}: {first} are enough for the first build and {n - 1} edits", flush=True)
    return bad


def rows_of_a_crate(derust, threads):
    """Each reading of a body may need more rows of its crate, which has so many: when they are used up the crate gets more, and nobody hears of it."""
    global crates
    lines = "".join(f't += *std::hint::black_box(&({i} + X)); t += [0u8; 1 + {i} % 7].len() as u32; t += "a{i}".len() as u32;' for i in range(700))
    usual, crates = crates, lambda n: [("base", "lib", [], f"const X: u32 = 1; pub fn x() -> u32 {{ let mut t = {n}; {lines} t }}", None), ("says", "bin", ["base"], 'fn main() { println!("{}", base::x()); }', None)]
    try:
        with tempfile.TemporaryDirectory() as d:
            os.environ["PROJECT_LOG"] = "1"
            b = Build(derust, Path(d), "", threads)
            del os.environ["PROJECT_LOG"]
            codes, outputs = [b.answer()], []
            for n in range(1, 25):
                codes.append(b.edit(n))
                outputs.append(int(subprocess.run([b.at / "says-says"], capture_output=True, text=True, timeout=10).stdout or 0) - n)
            b.end()
            if any(codes) or len(set(outputs)) != 1 or "error" in b.text():
                return [f"rows of a crate, {threads}: the builds end with {codes}, the program says {outputs}\n{b.text()[-600:]}"]
            return [] if "rows were too few" in b.text() else [f"rows of a crate, {threads}: they were not used up, so this tests nothing"]
    finally:
        crates = usual


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("derust")
    a.add_argument("names", nargs="*")
    a.add_argument("-j", type=int, default=4, help="so many at once")
    o = a.parse_args()
    jobs = [(os.path.abspath(o.derust), name, threads) for threads in ("-j1", "-j8") for name in o.names or TABLES]
    with ThreadPoolExecutor(o.j) as pool:
        bad = [x for l in pool.map(lambda x: test(*x), jobs) for x in l]
    for threads in ("-j1", "-j8") if not o.names else ():
        jobs.append(threads)
        bad += rows_of_a_crate(os.path.abspath(o.derust), threads)
    print("\n".join(bad))
    print(f"full_tables: {len(jobs)} tests, {len(bad)} failed")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
