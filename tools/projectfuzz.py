#!/usr/bin/env python3
"""projectfuzz.py DERUST [-n N] [-s SEED] [-j JOBS] [--keep DIR] [--without PART,..] [--reduce]: random projects of many small crates, each built as a whole in one process (docs/design/engine.md).

A project has 3 to 30 libraries with random edges, of which some exist in two versions, and a few programs. What they do with each other is in `PARTS`: generic code,
statics, thread locals, destructors, panics, closures, macros, traits, C libraries that call back, made files, build scripts, allocators. Each crate has options of its own.
The calls are those that cargo makes. They are done by rustc, by DERUST with a process for each, and by DERUST in one process: with one thread and with eight, in the order of the
plan and in others. All programs must say the same, and those of one process must be the same files each time. Some libraries have tests, whose programs are made too.
Then a process that stays builds the project, and again after each of a few edits, of which some have an error at first: it must give the files of a new build. DERUST_JITTER is set for the builds with eight threads:
with a compiler that has debug assertions threads meet by it that seldom do.
`-n 1 -s SEED` makes a project again, `--keep` keeps those that fail: `src/`, `plan`, and `calls` for a shell. `--reduce` makes them small first, as long as the fault is of the same kind."""
import argparse
import os
import random
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import signs
import rustversion  # rustc of the version that we follow

THREADS = "-j8"
SHARED = "dylib" if sys.platform == "darwin" else "so"
SECONDS = 30  # for one build in one process, which takes one or two; a run of a program has 10

# What all others need: a record of what was dropped and when, and whether a panic may happen.
BASE = """
use std::sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, Mutex};
static RECORD: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static CALM: AtomicBool = AtomicBool::new(false);
pub static MADE: AtomicU64 = AtomicU64::new(0);
pub fn note(x: u64) { RECORD.lock().unwrap_or_else(|e| e.into_inner()).push(x) }
pub fn record() -> u64 { RECORD.lock().unwrap_or_else(|e| e.into_inner()).drain(..).fold(7, |h, x| (h ^ x).wrapping_mul(0x100_0000_01b3).rotate_left(5)) }
pub fn be_calm() { CALM.store(true, SeqCst) }
pub fn is_calm() -> bool { CALM.load(SeqCst) }
pub struct Counts;
unsafe impl std::alloc::GlobalAlloc for Counts {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 { MADE.fetch_add(1, SeqCst); unsafe { std::alloc::System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) { unsafe { std::alloc::System.dealloc(p, l) } }
}
unsafe extern "C" { fn who_am_i() -> u64; }
pub fn who() -> u64 { unsafe { who_am_i() } }
"""

# Macros that are programs themselves: one of each kind. What they make depends on the number of tokens, which all compilers count in the same way.
MACROS = """
extern crate proc_macro;
use proc_macro::{TokenStream, TokenTree};
static USED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[proc_macro] pub fn count(x: TokenStream) -> TokenStream { USED.fetch_add(1, std::sync::atomic::Ordering::SeqCst); format!("({}u64 + CONSTANT)", x.into_iter().count()).parse().unwrap() }
#[proc_macro_derive(Tokens, attributes(tokens))] pub fn tokens(x: TokenStream) -> TokenStream {
    let all: Vec<TokenTree> = x.into_iter().collect();
    let at = all.iter().position(|t| t.to_string() == "struct").unwrap();
    format!("impl {} {{ pub fn tokens(&self) -> u64 {{ {} }} }}", all[at + 1], all.len()).parse().unwrap()
}
#[proc_macro_attribute] pub fn beside(name: TokenStream, item: TokenStream) -> TokenStream {
    let made: TokenStream = format!("pub fn {name}(x: u64) -> u64 {{ x.rotate_left(CONSTANT % 60) }}").parse().unwrap();
    item.into_iter().chain(made).collect()
}
"""


class Library:
    """A crate that others use. `parts`: the names in `PARTS` of what it has."""

    def __init__(self, number, name, version, edition, options, parts, needs, constant):
        self.number, self.name, self.version, self.edition, self.options, self.parts = number, name, version, edition, options, parts
        self.needs = needs  # [(the name that this crate has for it, library)]
        self.constant = constant
        self.id = f"{name}_v{version}"


def calls_of(chance, needs, count, argument):
    """Expressions of type u64 that use what is in `needs`."""
    all_calls = [(alias, part) for alias, library in needs for part in library.parts]
    names = dict(needs)
    return [call_of(chance, names[alias], part, alias, argument) for alias, part in (chance.choice(all_calls) for _ in range(count))] if all_calls else []


def call_of(chance, library, part, alias, argument):
    """An expression of type u64 that uses `part` of `library`, which has the name `alias`."""
    if part == "signs":
        call = chance.choice(signs_of(library)).call(chance, f"{alias}::")
        return f"{call}.bytes().fold({argument}, |h: u64, b| h.rotate_left(5) ^ b as u64)"
    return PARTS[part][1](chance, alias, argument)


def signs_of(l):
    return signs.some_macros(l.constant, "signs", 3, count="$crate::count", export=True)


def summed(calls):
    return "".join(f".wrapping_mul(31).wrapping_add({x})" for x in calls)


# No sum may overflow: whether that panics in code of a library that a program makes is up to the options of either, and to what rustc takes in.
# Per part: what a library `l` has, given the calls of others that it makes, and an expression that uses it by the name `p`.
def plain(l, inner):
    return f"pub const K: u64 = {l.constant};\npub fn plain(x: u64) -> u64 {{ let y = x ^ K; y.rotate_left({l.constant % 60}){summed(inner('y'))} }}"


def generic(l, inner):
    return f"""pub fn generic<T: Copy + Into<u64> + std::fmt::Debug>(x: T) -> u64 {{
    static CALLED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new({l.constant});
    let n = CALLED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let mut v: Vec<(T, String)> = (0..n % 5 + 1).map(|i| (x, format!("{{x:?}}{{i}}"))).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    let y = v.iter().map(|x| x.0.into().wrapping_add(x.1.len() as u64)).fold(0, u64::wrapping_add);
    y{summed(inner('y'))}
}}"""


def dropped(l, inner):
    return f"""pub struct Told<T: Into<u64> + Copy>(pub T, pub u64);
impl<T: Into<u64> + Copy> Drop for Told<T> {{ fn drop(&mut self) {{ base::note(self.0.into() ^ self.1 << 8 ^ {l.constant}) }} }}
pub fn dropped(x: u64) -> u64 {{
    let _first = Told(x, 1);
    let list = vec![Told(x as u8, 2), Told(3, 3)];
    let kept = if x % 3 == 0 {{ Some(Told(x as u32, 4)) }} else {{ None }};
    let y = list.len() as u64 + kept.as_ref().map_or(0, |t| t.1);
    if x % 2 == 0 {{ drop(list) }}
    y{summed(inner('y'))}
}}"""


def panics(l, inner):
    return f"""struct Leaves(u64);
impl Drop for Leaves {{ fn drop(&mut self) {{ base::note(self.0 ^ {l.constant} << 3) }} }}
pub fn risky<T: Into<u64>>(x: T) -> u64 {{
    let y: u64 = x.into();
    let _a = Leaves(y);
    let words: Vec<String> = (0..y % 9).map(|i| i.to_string()).collect();
    if y % 4 == 1 && !base::is_calm() {{ panic!("{l.id} {{}}", words.len()) }}
    let _b = Leaves(y + 1);
    y.wrapping_add(words.concat().len() as u64){summed(inner('y'))}
}}
pub fn caught(x: u64) -> u64 {{
    std::panic::catch_unwind(|| risky(x as u16)).unwrap_or_else(|e| e.downcast_ref::<String>().map_or(5, |s| s.len() as u64))
}}"""


def closures(l, inner):
    return f"""pub fn closure(k: u64) -> impl Fn(u64) -> u64 + Clone + Send {{
    let text = k.to_string();
    move |x| {{ let y = x.wrapping_mul(k | 1).wrapping_add(text.len() as u64 + {l.constant}); y{summed(inner('y'))} }}
}}
pub fn boxed(k: u64) -> Box<dyn Fn(u64) -> u64 + Send + Sync> {{ let s = String::from("{l.id}"); Box::new(move |x| x.wrapping_add(k) ^ s.len() as u64) }}
pub fn over<F: FnMut(u64) -> u64>(n: u64, mut f: F) -> u64 {{ let mut y = {l.constant}; for i in 0..n {{ y = f(y ^ i) }} y }}"""


def traits(l, inner):
    return f"""pub trait Shape {{ const SIDES: u64 = {l.constant % 9}; fn area(&self) -> u64; fn twice(&self) -> u64 {{ self.area().wrapping_mul(2).wrapping_add(Self::SIDES) }} }}
impl Shape for u8 {{ fn area(&self) -> u64 {{ *self as u64 + {l.constant} }} }}
impl<T: Shape> Shape for Vec<T> {{ const SIDES: u64 = T::SIDES + 1; fn area(&self) -> u64 {{ self.iter().map(|x| x.twice()).fold(1, u64::wrapping_add) }} }}
impl<T: Shape> Shape for Option<T> {{ fn area(&self) -> u64 {{ let y = self.as_ref().map_or(3, T::area); y{summed(inner('y'))} }} fn twice(&self) -> u64 {{ self.area() }} }}
pub trait Named {{ fn named(&self) -> u64; }}
impl<T: std::fmt::Debug> Named for T {{ fn named(&self) -> u64 {{ format!("{{self:?}}").bytes().fold({l.constant}, |h, b| h.wrapping_mul(33) ^ b as u64) }} }}
pub fn total(l: &[&dyn Named]) -> u64 {{ l.iter().map(|x| x.named()).fold(0, u64::wrapping_add) }}"""


def macros(l, inner):
    return f"""pub fn of_macro(x: u64) -> u64 {{ x.wrapping_add({l.constant}){summed(inner('x'))} }}
#[macro_export] macro_rules! mix {{ ($x:expr) => {{ {{ let x: u64 = $x; $crate::of_macro(x) ^ $crate::mix!(@ x, {l.constant % 7}) }} }}; (@ $x:ident, $k:literal) => {{ $x.wrapping_mul($k) }} }}
#[macro_export] macro_rules! make {{ ($name:ident) => {{ #[derive(Clone, Debug, PartialEq, Default)] pub struct $name {{ pub a: u64, pub b: Vec<u8> }} impl $name {{ pub fn of(x: u64) -> u64 {{ let s = Self {{ a: x, b: vec![1; (x % 6) as usize] }}; if s == s.clone() {{ $crate::of_macro(s.a).wrapping_add(s.b.len() as u64) }} else {{ 0 }} }} }} }} }}"""


def statics(l, inner):
    return f"""pub static TABLE: [u64; 5] = [{l.constant}, 1, {l.constant % 13}, 4, 9];
static LATER: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();
thread_local! {{ static HERE: std::cell::Cell<u64> = const {{ std::cell::Cell::new({l.constant % 100}) }}; static LIST: std::cell::RefCell<Vec<u64>> = std::cell::RefCell::new(vec![{l.constant % 11}]); }}
#[inline] pub fn counted(x: u64) -> u64 {{
    let n = HERE.with(|h| {{ h.set(h.get() + 1); h.get() }});
    let m = LIST.with_borrow_mut(|l| {{ l.push(x); l.len() as u64 }});
    let y = LATER.get_or_init(|| TABLE.iter().map(|t| x.wrapping_add(*t)).collect())[(n % 5) as usize];
    y.wrapping_add(n * 1000 + m){summed(inner('y'))}
}}
pub fn in_thread(x: u64) -> u64 {{ std::thread::spawn(move || counted(x)).join().unwrap_or(1) }}"""


def files(l, inner):
    return f"""mod made {{ include!("{l.id}_made.rs"); }}
macro_rules! text {{ ($($x:tt)*) => {{ include_str!(concat!($($x)*, "_text.txt")) }} }}
pub fn read<T: Default + Into<u64>>(x: u64) -> u64 {{ let y = text!("{l.id}").len() as u64 + made::made(x) + T::default().into(); y{summed(inner('y'))} }}"""


def script(l, inner):
    return f"""mod built {{ include!(concat!(env!("OUT_DIR"), "/built.rs")); }}
pub fn built(x: u64) -> u64 {{ let y = built::BUILT.iter().fold(x, |h, b| h.rotate_left(3) ^ b); y{summed(inner('y'))} }}"""


def foreign(l, inner):
    return f"""#[link(name = "c_{l.id}", kind = "static")] unsafe extern "C" {{ fn c_{l.id}(x: u32) -> u32; static mut c_kept_{l.id}: u32; }}
#[unsafe(no_mangle)] pub extern "C" fn back_{l.id}(x: u32) -> u32 {{ let y = x as u64; (y{summed(inner('y'))}) as u32 }}
pub fn foreign(x: u64) -> u64 {{ unsafe {{ let r = c_{l.id}(x as u32) as u64; r << 8 ^ c_kept_{l.id} as u64 }} }}"""


def options(l, inner):
    return f"""pub fn options(x: u64) -> u64 {{
    let mut y = x;
    if cfg!(debug_assertions) {{ y ^= 0x55 }}
    if cfg!(feature = "more") {{ y = y.rotate_left(9) }}
    #[cfg(feature = "other")] {{ y = !y }}
    debug_assert!({{ y = y.wrapping_add(1); true }});
    y{summed(inner('y'))}
}}
pub mod other {{ #[inline(always)] pub fn first() -> char {{ module_path!().chars().next().unwrap_or(' ') }} }}"""


def derived(l, inner):
    return f"""#[derive(mac::Tokens, Clone, Debug)] pub struct Counted {{ #[tokens] pub a: u64, pub b: [u8; {l.constant % 5}] }}
#[mac::beside(beside_{l.constant % 7})] pub fn derived(x: u64) -> u64 {{
    let c = Counted {{ a: x, b: Default::default() }};
    let y = c.clone().a ^ c.tokens().wrapping_mul(mac::count!(a b [c d] {l.constant})) ^ beside_{l.constant % 7}(x);
    y{summed(inner('y'))}
}}"""


def many_signs(l, inner):
    return f"""#[path = "{l.id}_signs.rs"] #[macro_use] mod signs;
pub fn of_signs(x: u64) -> u64 {{ let y = count!(<- ... - <= x).len() as u64 ^ x; y{summed(inner('y'))} }}"""


SMALL = ("u8", "u16", "u32")
PARTS = {
    "plain": (plain, lambda c, p, a: c.choice([f"{p}::plain({a})", f"[1, {a}].map({p}::plain)[1]", f"{p}::K"])),
    "generic": (generic, lambda c, p, a: f"{p}::generic(({a}) as {c.choice([*SMALL, 'u64'])})"),
    "dropped": (dropped, lambda c, p, a: c.choice([f"{p}::dropped({a})", f"{{ let t = {p}::Told(({a}) as {c.choice(SMALL)}, 9); t.1 }}", f"Some({p}::Told({a}, 6)).map_or(0, |t| t.0)"])),
    "panics": (panics, lambda c, p, a: c.choice([f"{p}::caught({a})", f"std::panic::catch_unwind(|| {p}::risky(1u8)).unwrap_or(8)"])),
    "closures": (closures, lambda c, p, a: c.choice([f"{p}::closure(3)({a})", f"{p}::boxed({a})(5)", f"{p}::over(({a}) % 5, |x| x.wrapping_mul(7))", f"{{ let f = {p}::closure({a}); let g = f.clone(); g(f(1)) }}"])),
    "traits": (traits, lambda c, p, a: c.choice([f"{p}::Shape::twice(&vec![Some(({a}) as u8), None])", f"{p}::total(&[&({a}), &\"x\", &Some(1u8)])", f"{{ struct Own(u64); impl {p}::Shape for Own {{ fn area(&self) -> u64 {{ self.0 }} }} {p}::Shape::twice(&vec![Own({a})]) }}"])),
    "macros": (macros, lambda c, p, a: c.choice([f"{p}::mix!({a})", f"{{ {p}::make!(Here); Here::of({a}) }}"])),
    "signs": (many_signs, None),  # see `call_of`
    "statics": (statics, lambda c, p, a: c.choice([f"{p}::counted({a})", f"{p}::in_thread({a})", f"{p}::TABLE[(({a}) % 5) as usize]"])),
    "files": (files, lambda c, p, a: f"{p}::read::<{c.choice(SMALL)}>({a})"),
    "script": (script, lambda c, p, a: f"{p}::built({a})"),
    "foreign": (foreign, lambda c, p, a: f"{p}::foreign({a})"),
    "derived": (derived, lambda c, p, a: c.choice([f"{p}::derived({a})", f"{p}::Counted {{ a: {a}, b: Default::default() }}.tokens()"])),
    "options": (options, lambda c, p, a: c.choice([f"{p}::options({a})", f"{p}::other::first() as u64"])),
}


class Call:
    """One line of a plan. `file`: what it makes, below the folder for all output, without its ending."""

    def __init__(self, kind, name, needs, words, environment=()):
        self.kind, self.name, self.needs, self.words, self.environment = kind, name, needs, words, dict(environment)


class Project:
    def __init__(self, seed, without=()):
        self.chance = chance = random.Random(seed)
        self.seed = seed
        self.way = None  # the one of `examine` in which it failed
        self.files = {}  # below the folder of the project
        self.c = {}  # name of the library: text
        self.calls = []
        base = Library(0, "base", 1, "2021", [], [], [], 0)
        self.files["src/base.rs"] = BASE
        self.numbers = {base: self.library(base, [])}
        self.macros = Library(-1, "mac", 1, "2021", [], [], [], chance.randrange(1, 999))
        if "derived" not in without:
            self.files["src/mac.rs"] = MACROS.replace("CONSTANT", str(self.macros.constant))
            words = self.words("mac", "mac", "2021", "proc-macro", [])
            self.numbers[self.macros] = self.add(Call("P", "mac", [], [*words, "--extern", "proc_macro"]))
        parts = [p for p in PARTS if p not in without]
        libraries = [base]
        for i in range(1, chance.choice([3, 5, 8, 12, 20, 30]) + 1):
            libraries.append(self.random_library(i, libraries, parts))
        for l in libraries[1:]:
            if "tests" not in without and chance.random() < 0.15:
                self.test_program(l)
        for i in range(chance.randint(2, 6)):
            self.program(i, libraries)

    def random_library(self, i, libraries, parts):
        chance = self.chance
        others = libraries[1:]
        # A second version of one that is there, for whom comes later.
        old = chance.choice(others) if others and chance.random() < 0.12 else None
        name, version = (old.name, max(l.version for l in others if l.name == old.name) + 1) if old else (f"l{i}", 1)
        near = others[-6:] if chance.random() < 0.6 else others
        needs = [(f"d{k}" if chance.random() < 0.2 or [l.name for l in near].count(l.name) > 1 or l.name == name else l.name, l) for k, l in enumerate(chance.sample(near, min(len(near), chance.choice([0, 1, 1, 2, 3, 5]))))]
        options = []
        if chance.random() < 0.3:
            options += ["-C", f"debug-assertions={chance.choice(['on', 'off'])}"]
        options += [w for f in ("more", "other") if chance.random() < 0.3 for w in ("--cfg", f'feature="{f}"')]
        l = Library(i, name, version, chance.choice(["2018", "2021", "2021", "2024"]), options, chance.sample(parts, chance.randint(1, min(6, len(parts)))), needs, chance.randrange(1, 1 << 20))
        # Some only hand on what is below.
        exports = "".join(f"pub use {alias} as below_{alias};\n" for alias, _ in needs if chance.random() < 0.3)
        inner = lambda argument: calls_of(chance, needs, chance.choice([0, 1, 1, 2]), argument)
        self.files[f"src/{l.id}.rs"] = "#![allow(unused, static_mut_refs)]\n" + exports + "\n".join(PARTS[p][0](l, inner) for p in l.parts) + "\n"
        extra = []
        if "signs" in l.parts:
            self.files[f"src/{l.id}_signs.rs"] = "#[macro_export] " + signs.COUNT + "".join(m.text for m in signs_of(l))
        if "files" in l.parts:
            self.files[f"src/{l.id}_made.rs"] = f"pub fn made(x: u64) -> u64 {{ x % {l.constant} + {chance.randrange(99)} }}\n"
            self.files[f"src/{l.id}_text.txt"] = "text " * chance.randrange(9)
        if "script" in l.parts:
            extra = [self.build_script(l)]
        if "foreign" in l.parts:
            # The names that are only for one file are the same in all.
            self.c[f"c_{l.id}"] = f"unsigned back_{l.id}(unsigned); unsigned c_kept_{l.id} = {i}; static unsigned state = {l.constant}; static unsigned table[4] = {{ {i}, 2, 3, {i * i} }};\n" \
                f"static unsigned step(unsigned x) {{ state += x; return table[x & 3] + state; }}\nunsigned c_{l.id}(unsigned x) {{ c_kept_{l.id}++; return back_{l.id}(step(x)) ^ step(1); }}\n"
        self.numbers[l] = self.library(l, extra)
        return l

    def build_script(self, l):
        name = f"build_{l.id}"
        self.files[f"src/{name}.rs"] = f'fn main() {{ let to = std::env::var("OUT_DIR").unwrap(); std::fs::write(format!("{{to}}/built.rs"), format!("pub const BUILT: &[u64] = &{{:?}};", (0..{l.constant % 40}u64).map(|x| x * x).collect::<Vec<_>>())).unwrap(); }}\n'
        made = self.add(Call("P", name, [], self.words(name, name, "2021", "bin", [])))
        return self.add(Call("R", l.id, [made], [f"@OUT@/{name}-{name}"], {"OUT_DIR": f"@OUT@/out_{l.id}"}))

    def add(self, call):
        self.calls.append(call)
        return len(self.calls) - 1

    def words(self, name, id, edition, kind, needs):
        ending = "rmeta" if kind == "lib" else "rlib"
        words = ["--crate-name", name, f"--edition={edition}", f"@TOP@/src/{id}.rs", "--crate-type", kind, "--out-dir", "@OUT@", "--emit=metadata,link" if kind == "lib" else "--emit=link"]
        words += ["-C", f"metadata={id}", "-C", f"extra-filename=-{id}", "--cap-lints", "allow", "-L", "dependency=@OUT@", "-L", "native=@TOP@/c"]
        return words + [w for alias, l in needs for w in ("--extern", f"{alias}=@OUT@/lib{l.name}-{l.id if l.number > 0 else l.name}.{ending if l.number >= 0 else SHARED}")]

    def all_below(self, needs):
        found = set()
        todo = [l for _, l in needs]
        while todo:
            l = todo.pop()
            if l not in found:
                found.add(l)
                todo += [x for _, x in l.needs]
        return found

    def library(self, l, extra):
        base = [] if l.number == 0 else [("base", next(iter(self.numbers)))]
        if "derived" in l.parts:
            base.append(("mac", self.macros))
        l.needs = base + l.needs
        id = l.id if l.number else "base"
        environment = {"OUT_DIR": f"@OUT@/out_{l.id}"} if extra else {}
        return self.add(Call("L", id, sorted({*extra, *(self.numbers[x] for x in self.all_below(l.needs))}), self.words(l.name, id, l.edition, "lib", l.needs) + l.options, environment))

    def program(self, i, libraries):
        chance = self.chance
        name = f"p{i}"
        others = libraries[1:]
        needs = [(f"n{k}", l) for k, l in enumerate(chance.sample(others, min(len(others), chance.randint(1, 6))))]
        aborts = chance.random() < 0.35
        options = ["-C", "panic=abort"] if aborts else []
        if chance.random() < 0.4:
            options += ["-C", f"opt-level={chance.choice([1, 2, 3])}"]
        if chance.random() < 0.3:
            options += ["-C", f"debug-assertions={chance.choice(['on', 'off'])}"]
        counts = chance.random() < 0.35
        lines = [f'println!("{k} {{}}", {call});' for k, call in enumerate(calls_of(chance, needs, chance.randint(4, 14), "x"))]
        # What a crate makes at one place must not depend on whose code came first.
        lines.insert(chance.randrange(len(lines) + 1), 'println!("record {}", base::record());')
        text = "#![allow(unused)]\n" + ("#[global_allocator] static COUNTS: base::Counts = base::Counts;\n" if counts else "")
        text += f'#[unsafe(no_mangle)] extern "C" fn who_am_i() -> u64 {{ {i} }}\nfn main() {{\n    ' + ("base::be_calm();\n    " if aborts else "")
        text += "std::panic::set_hook(Box::new(|_| ()));\n    let x = std::env::args().count() as u64 + " + str(chance.randrange(1000)) + ";\n    " + "\n    ".join(lines)
        text += '\n    println!("{} {} {}", base::who(), base::record(), base::MADE.load(std::sync::atomic::Ordering::SeqCst) > 0);\n}\n'
        self.files[f"src/{name}.rs"] = text
        needs = [("base", libraries[0]), *needs]
        self.add(Call("P", name, sorted(self.numbers[l] for l in self.all_below(needs)), self.words(name, name, chance.choice(["2021", "2024"]), "bin", needs) + options))

    def test_program(self, l):
        name = f"t_{l.id}"
        call = call_of(self.chance, l, l.parts[0], "crate", "x")
        self.files[f"src/{l.id}.rs"] += f"""#[cfg(test)] mod tests {{
    #[unsafe(no_mangle)] extern "C" fn who_am_i() -> u64 {{ {l.number} }}
    #[test] fn says() {{ let x = base::who(); println!("{{}}", {call}); }}
    #[test] #[should_panic(expected = "in a test")] fn stops() {{ let _v = vec![1, 2]; panic!("in a test") }}
    #[test] #[ignore] fn left_out() {{}}
}}
"""
        lib = self.calls[self.numbers[l]]
        words = [w for w in lib.words if w not in ("--crate-type", "lib")]
        words = [{"--emit=metadata,link": "--emit=link", f"metadata={l.id}": f"metadata={name}", f"extra-filename=-{l.id}": f"extra-filename=-{name}"}.get(w, w.replace(".rmeta", ".rlib")) for w in words]
        words[words.index("--crate-name") + 1] = name
        self.add(Call("P", name, lib.needs, [*words, "--test"], lib.environment))

    def programs(self):
        return [c.name for c in self.calls if c.kind == "P" and c.name != "mac" and not c.name.startswith("build_")]

    def copy(self):
        other = Project.__new__(Project)
        other.__dict__.update(self.__dict__, files=dict(self.files), calls=list(self.calls))
        return other

    # ---- on the disk ----

    def write(self, top):
        self.top = top
        for old in ("src", "c"):
            shutil.rmtree(top / old, ignore_errors=True)
        for name, text in self.files.items():
            path = top / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        (top / "c").mkdir()
        for name, text in self.c.items():
            (top / "c" / f"{name}.c").write_text(text)
            subprocess.run(["cc", "-c", "-O1", "-fPIC", f"{name}.c", "-o", f"{name}.o"], cwd=top / "c", check=True)
            subprocess.run(["ar", "rcs", f"lib{name}.a", f"{name}.o"], cwd=top / "c", check=True)

    def folder(self, way):
        """An empty one for all that is made, with the folders of the build scripts."""
        out = self.top / way
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir()
        for c in self.calls:
            if c.kind == "R":
                (out / f"out_{c.name}").mkdir()
        return out

    def filled(self, text, out):
        return text.replace("@OUT@", str(out)).replace("@TOP@", str(self.top))

    def one_by_one(self, compiler, way):
        """A process for each call. What went wrong, or None."""
        out = self.folder(way)
        for c in self.calls:
            words = [self.filled(w, out) for w in c.words]
            env = {**os.environ, **{n: self.filled(v, out) for n, v in c.environment.items()}}
            try:
                done = subprocess.run(words if c.kind == "R" else [*compiler, *words], env=env, cwd=self.top, capture_output=True, text=True, errors="replace", timeout=SECONDS)
            except subprocess.TimeoutExpired:
                return f"{c.name} hangs"
            if done.returncode:
                return f"{c.name}: {said(done.stderr)}"

    def plan(self, out, order=None):
        """The text of a plan, in the order of `self.calls` or in another, each call behind those that it needs."""
        order = order or list(range(len(self.calls)))
        place = {old: new for new, old in enumerate(order)}
        lines = []
        for i in order:
            c = self.calls[i]
            words = [c.kind, " ".join(str(place[n]) for n in sorted(c.needs)), "\x1d" + str(self.top), *(f"\x1e{n}={v}" for n, v in c.environment.items()), *c.words]
            lines.append(self.filled("\x1f".join(words), out) + "\n")
        return "".join(lines)

    def shuffled(self, seed):
        chance, order = random.Random(seed), []
        while len(order) < len(self.calls):
            order.append(chance.choice([i for i in range(len(self.calls)) if i not in order and {*self.calls[i].needs} <= {*order}]))
        return order

    def in_one(self, compiler, options, order=None):
        out = self.folder("one")
        (self.top / "plan").write_text(self.plan(out, order))
        env = {**os.environ, "DERUST_WORLD": str(self.top / "plan"), "RUSTC_BOOTSTRAP": "1"}  # for `-Z`
        if THREADS in options:
            env["DERUST_JITTER"] = str(self.seed)
        try:
            done = subprocess.run([compiler, "x.rs", *options], env=env, cwd=self.top, capture_output=True, text=True, errors="replace", timeout=SECONDS)
        except subprocess.TimeoutExpired:
            return "hangs"
        if done.returncode or "panicked at" in done.stderr:
            return said(done.stderr) or f"exit {done.returncode}"

    def outputs(self, way):
        """What each program says."""
        result = {}
        for name in self.programs():
            file = self.top / way / f"{name}-{name}"
            try:
                words = ["--test-threads=1", "--nocapture"] if name.startswith("t_") else []
                done = subprocess.run([file, *words], capture_output=True, text=True, errors="replace", timeout=10, cwd=self.top)
                result[name] = re.sub(r"finished in [\d.]+s", "finished", done.stdout) + (f"exit {done.returncode}: {done.stderr[-200:]}" if done.returncode else "")
            except (OSError, subprocess.TimeoutExpired) as e:
                result[name] = type(e).__name__
        return result

    def bytes(self):
        return {name: (self.top / "one" / f"{name}-{name}").read_bytes() for name in self.programs() if (self.top / "one" / f"{name}-{name}").exists()}


# ---- small ones ----

def without_call(project, i):
    """The project without call `i`, which nobody needs."""
    if any(i in c.needs for c in project.calls):
        return None
    smaller = project.copy()
    smaller.calls = [Call(c.kind, c.name, [n - (n > i) for n in c.needs], c.words, c.environment) for k, c in enumerate(project.calls) if k != i]
    return smaller


def without_need(project, i, need):
    """The same, but call `i` is not given the library `need` any more, nor what only that leads to."""
    c = project.calls[i]
    file = f"/lib{project.calls[need].words[1]}-{project.calls[need].name}." if project.calls[need].kind == "L" else None
    at = [k for k, w in enumerate(c.words) if file and w.partition("=")[2].find(file) >= 0]
    if not at:
        return None
    words = [w for k, w in enumerate(c.words) if k not in (at[0], at[0] - 1)]
    direct = {n for n in c.needs if project.calls[n].kind == "R" or any(f"/lib{project.calls[n].words[1]}-{project.calls[n].name}." in w for w in words)}
    needs = sorted({x for n in direct for x in (n, *project.calls[n].needs)})
    smaller = project.copy()
    smaller.calls[i] = Call(c.kind, c.name, needs, words, c.environment)
    return smaller


def without_text(project, file, begin, end, put=""):
    smaller = project.copy()
    smaller.files[file] = project.files[file][:begin] + put + project.files[file][end:]
    return smaller


def closing(text, at):
    """Behind the bracket that closes the one at `at`; texts with brackets in them are not looked at."""
    depth = 0
    for i in range(at, len(text)):
        depth += (text[i] in "([{") - (text[i] in ")]}")
        if depth == 0:
            return i + 1
    return len(text)


def pieces(text):
    """What may go from a source: whole items, then statements and calls. (begin, end, what comes there)"""
    items, begin, depth = [], 0, 0
    for i, letter in enumerate(text):
        depth += (letter in "([{") - (letter in ")]}")
        if letter == "\n" and depth == 0:
            items.append((begin, i + 1, ""))
            begin = i + 1
    lines, at = [], 0
    for line in text.splitlines(True):
        lines.append((at, at + len(line), ""))
        at += len(line)
    sums = [(m.start(), closing(text, m.end() - 1), "") for m in re.finditer(r"\.wrapping_mul\(31\)\.wrapping_add\(", text)]
    statements = [(m.start() + 1, m.end(), "") for m in re.finditer(r"[;{}] *(let|if|use|drop)[^;{}]*;", text)]
    printed = [(m.end(), closing(text, m.start() + 8) - 1, "1u64") for m in re.finditer(r'println!\("\d+ \{\}", ', text)]
    return items + lines + sums + statements + [p for p in printed if text[p[0] : p[1]] != "1u64"]


def reduced(project, args, kind, seconds):
    """A smaller project with a fault of this kind, found within so many seconds."""
    end = time.time() + seconds

    def fails(smaller):
        smaller.write(project.top)
        fault = examine(smaller, args, only=kind)
        return fault is not None and fault[0] == kind

    def tries(best):
        for i in reversed(range(len(best.calls))):
            yield lambda b, i=i: without_call(b, i) if i < len(b.calls) else None
        for i in reversed(range(len(best.calls))):
            for need in reversed(range(i)):
                yield lambda b, i=i, need=need: without_need(b, i, need) if i < len(b.calls) and need in b.calls[i].needs else None
        for i in range(len(best.calls)):
            for option in ("-C", "--cfg"):
                yield lambda b, i=i, option=option: without_options(b, i, option) if i < len(b.calls) else None
        names = {f"src/{c.name}.rs" for c in best.calls}
        for file in sorted(names & set(best.files)):
            for k in reversed(range(len(pieces(best.files[file])))):
                def cut(b, file=file, k=k):
                    found = pieces(b.files[file])
                    return without_text(b, file, *found[k]) if k < len(found) else None
                yield cut

    while time.time() < end:
        before = project
        for attempt in tries(project):
            smaller = attempt(project)
            if time.time() > end:
                break
            if smaller and fails(smaller):
                project = smaller
        if project is before:
            break
    project.write(project.top)
    return project


def without_options(project, i, option):
    """Without the options for this crate alone, which stand at the end."""
    c = project.calls[i]
    at = c.words.index("native=@TOP@/c") + 1 if "native=@TOP@/c" in c.words else len(c.words)
    words = [w for k, w in enumerate(c.words) if k < at or not (w == option or c.words[k - 1] == option)]
    if words == c.words:
        return None
    smaller = project.copy()
    smaller.calls[i] = Call(c.kind, c.name, c.needs, words, c.environment)
    return smaller


def edit(project, chance, texts=True):
    """Changes a source as somebody would: a number, a line that moves the others, or a file that is only included. Gives its name."""
    crates = [f"src/{c.name}.rs" for c in project.calls if f"src/{c.name}.rs" in project.files]
    file = chance.choice(crates + [n for n in project.files if n.endswith("_made.rs") or texts and n.endswith(".txt")])
    text = project.files[file]
    numbers = list(re.finditer(r"\b\d{3,}\b", text))
    if file.endswith(".txt"):
        text += "more "
    elif numbers and chance.random() < 0.7:
        m = chance.choice(numbers)
        text = f"{text[: m.start()]}{int(m[0]) + 1}{text[m.end() :]}"
    else:
        text = text.replace("\n", "\n// This moves the lines behind it.\n", 1)
    project.files[file] = text
    (project.top / file).write_text(text)
    return file


def broken(project, chance):
    """Writes a source with an error, mostly: within a body, or a new fn that is wrong. The next build with the old text must not know of it. Gives its path."""
    file = chance.choice([f"src/{c.name}.rs" for c in project.calls if f"src/{c.name}.rs" in project.files])
    text = project.files[file]
    numbers = list(re.finditer(r"\b\d{3,}\b", text))
    if numbers and chance.random() < 0.7:
        m = chance.choice(numbers)
        text = text[: m.start()] + '("no number")' + text[m.end() :]
    else:
        text += '\npub fn is_wrong() -> u8 { "no number" }\n'
    (project.top / file).write_text(text)
    return file


def edited(project, args, times=3):
    """What a process that stays gives after edits, against a new one: what is wrong, or None."""
    chance, kept = random.Random(project.seed), dict(project.files)
    out = project.folder("one")
    (project.top / "plan").write_text(project.plan(out))
    env = {**os.environ, "DERUST_WORLD": str(project.top / "plan"), "DERUST_STAY": "1", "RUSTC_BOOTSTRAP": "1"}
    after, changed, edits = [], [], 0
    told = project.top / "told"
    with open(told, "w") as messages, subprocess.Popen([args.derust, "x.rs", THREADS], env=env, cwd=project.top, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=messages, text=True) as p:
        clock = threading.Timer(SECONDS, p.kill)
        clock.start()
        answer = p.stdout.readline()
        while answer.startswith("built 0 ") and edits < times:
            time.sleep(0.05)  # a file that was changed just before it was read is read again
            if chance.random() < 0.5:
                file = broken(project, chance)
                changed.append(f"{file} with an error")
                for _ in range(chance.randint(1, 2)):
                    p.stdin.write("build\n")
                    p.stdin.flush()
                    answer = p.stdout.readline()
                (project.top / file).write_text(project.files[file])
                if not re.match("built [01] ", answer):
                    break
                time.sleep(0.05)
            edits += 1
            changed.append(edit(project, chance, "texts" not in args.without))
            p.stdin.write("build\n")
            p.stdin.flush()
            answer = p.stdout.readline()
            after.append((dict(project.files), project.bytes()))
        p.stdin.close()
        p.wait()
        clock.cancel()
    wrong = None if answer.startswith("built 0 ") else f"after the edits of {changed} it says {answer.strip()!r}, exit {p.returncode}: {said(told.read_text(errors='replace'))}"
    for n, (files, made) in enumerate(after if not wrong else []):
        project.files = files
        project.write(project.top)
        wrong = project.in_one(args.derust, [THREADS])
        new = project.bytes()
        other = [name for name in new if made.get(name) != new[name]]
        if other:
            wrong = f"after edit {n + 1} of {changed} {other[0]} is another file than from a new process"
        if wrong:
            break
    project.files = kept
    project.write(project.top)
    return wrong


def said(text):
    """The first error in the messages of a compiler."""
    lines = text.split("\n")
    at = next((i for i, l in enumerate(lines) if l.startswith("error") or "panicked at" in l), 0)
    return " | ".join(l.strip() for l in lines[at : at + 3] if l.strip())[:300]


def difference(theirs, ours):
    for name, text in theirs.items():
        if ours.get(name) != text:
            pairs = zip([*text.split("\n"), "", ""], [*ours.get(name, "").split("\n"), "", ""])
            a, b = next((x for x in pairs if x[0] != x[1]), ("", "the same, but shorter"))
            return f"{name} says {b[:100]!r} instead of {a[:100]!r}"


def examine(project, args, only=None):
    """(kind of fault, what), or None. `only`: a kind that is looked for. Which files are the same needs no rustc."""
    if only in ("BYTES", "EDITS"):
        right = None
    else:
        wrong = project.one_by_one(["rustc", f"+{rustversion.VERSION}"], "rustc")
        if wrong:
            return "INVALID", wrong
        right = project.outputs("rustc")
        wrong = project.one_by_one([args.derust, "-j1"], "alone") or difference(right, project.outputs("alone"))
        if wrong:
            return "ALONE", wrong
    first = None
    ways = enumerate([(["-j1"], False), (["-j1", "-Z", "body-order=1"], True), ([THREADS], False), ([THREADS, "-Z", "body-order=2"], True), ([THREADS], False)])
    for n, (options, shuffles) in ways:
        # The one that failed tells whether a smaller project does, too.
        if only and project.way is not None and n not in (0, project.way):
            continue
        order = project.shuffled(n) if shuffles else None
        way = " ".join(options) + (f", order {n}" if shuffles else "")
        wrong = project.in_one(args.derust, options, order) or right is not None and difference(right, project.outputs("one"))
        if wrong:
            project.way = n
            return "ONE", f"{way}: {wrong}"
        made = project.bytes()
        first = first or made
        other = [name for name in made if made[name] != first[name]]
        if other:
            project.way = n
            return "BYTES", f"{way}: {other[0]} is another file than with -j1"
    wrong = None if args.no_edits or only not in (None, "EDITS") else edited(project, args)
    if wrong:
        return "EDITS", wrong


def case(seed, args):
    with tempfile.TemporaryDirectory(prefix=f"project-{seed}-") as folder:
        project = Project(seed, args.without)
        project.write(Path(folder))
        fault = examine(project, args)
        if fault and args.reduce and fault[0] != "INVALID":
            project = reduced(project, args, fault[0], args.reduce)
            fault = examine(project, args, only=fault[0]) or (fault[0], fault[1] + " (not each time)")
        if fault and args.keep:
            to = Path(args.keep) / str(seed)
            shutil.rmtree(to, ignore_errors=True)
            project.write(Path(folder))
            shutil.copytree(folder, to, ignore=shutil.ignore_patterns("rustc", "alone", "one"))
            calls = [f"{' '.join(f'{n}={shlex.quote(v)}' for n, v in c.environment.items())} {'' if c.kind == 'R' else '$CC '}{shlex.join(c.words)}".strip() for c in project.calls]
            (to / "calls").write_text("\n".join(calls).replace("@TOP@", str(to)).replace("@OUT@", f"{to}/out") + "\n")
            (to / "fault").write_text(": ".join(fault) + "\n")
        return seed, len(project.calls), fault


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("derust", type=os.path.abspath)
    parser.add_argument("-n", type=int, default=20)
    parser.add_argument("-s", "--seed", type=int, default=1)
    parser.add_argument("-j", "--jobs", type=int, default=2, help="projects at a time; a build uses up to 8 threads")
    parser.add_argument("--keep")
    parser.add_argument("--reduce", type=int, nargs="?", const=600, default=0, help="for so many seconds at most (600)")
    parser.add_argument("--no-edits", action="store_true", help="no process that stays")
    parser.add_argument("--without", type=lambda x: x.split(","), default=[], help=f"parts to leave out: {', '.join(PARTS)}, tests, texts (edits of files that a macro names late)")
    args = parser.parse_args()
    os.environ.setdefault("RUSTUP_AUTO_INSTALL", "0")
    if shutil.disk_usage(tempfile.gettempdir()).free < 2 << 30:
        sys.exit("projectfuzz: less than 2 GB are free: all would fail")
    subprocess.run([args.derust, "--make-std"], capture_output=True, timeout=600)
    count, crates = Counter(), 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for seed, size, fault in pool.map(lambda s: case(s, args), range(args.seed, args.seed + args.n)):
            crates += size
            count[fault[0] if fault else "ok"] += 1
            if fault:
                print(f"{fault[0]} seed {seed} ({size} calls): {fault[1]}", flush=True)
    print(f"{args.n} projects of {crates} calls: " + ", ".join(f"{n} {kind}" for kind, n in count.most_common()))
    sys.exit(any(kind != "ok" for kind in count))


if __name__ == "__main__":
    main()
