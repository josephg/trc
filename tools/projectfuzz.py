#!/usr/bin/env python3
"""projectfuzz.py DERUST [-n N] [-s SEED] [-j JOBS] [--keep DIR] [--without PART,..] [--reduce]: random projects of many small crates, each built as a whole in one process (docs/design/engine.md).

A project has 3 to 30 libraries with random edges, of which some exist in two versions, and a few programs. What they do with each other is in `PARTS`: generic code,
statics, thread locals, destructors, panics, closures, macros, traits, C libraries that call back, made files, build scripts, allocators. Each crate has options of its own.
The calls are those that cargo makes. They are done by rustc, by DERUST with a process for each, and by DERUST in one process: with one thread and with eight, in the order of the
plan and in others. All programs must say the same, and those of one process must be the same files each time. Some libraries have tests, whose programs are made too.
DERUST_JITTER is set for the builds with eight threads: with a compiler that has debug assertions threads meet by it that seldom do.
Then a process that stays builds the project, and again after each of a row of edits (`EDITS`), right and wrong ones, and those that go back. After each a new process builds the same text.
Exit code, programs, errors with their places and warnings have to be equal. `--only-edits` does nothing else and needs no rustc: `--only-edits -n 4 --edits 500` is a run for a night, which
also tells how the memory grows. Faults of the engine that are in `KNOWN` are counted and do not fail; with `--known` it fails, too, when one of them is gone.
`--items` adds edits of types, signatures, impls, macros and modules, right and wrong ones (`ITEM_EDITS`), and tells how many of each sort changed a program or the errors; too few are a fault.
It is for a run by night, not for landings: today's engine will be replaced (designs/CORE.md, 10a). `--planted` shows for each sort that an engine that misses such an edit is found out.
What the edits can't show: a changed plan or environment, and what a build script prints; files that
a macro reads by itself; `-g`, other targets and real projects. Of messages only the first line and the places are compared; warnings only of the crates just edited, if the build succeeds;
if several crates have errors, only those that both builds tell something of.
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
from collections import Counter, defaultdict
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
pub fn placed(x: &[u64]) -> u64 { std::panic::Location::caller().column() as u64 + x[0] * who() + "ab".repeat(x[1] as usize).len() as u64 }
// Errors that come up when code is made, for whoever calls them: see `EDITS`.
pub fn late<T>() { const { assert!(size_of::<T>() > 1, "too small") } }
pub fn endless<T>(n: u32) { if n > 0 { endless::<(T,)>(n - 1) } }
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
    all_calls = [(alias, part) for alias, library in needs for part in library.parts for _ in range(6 if part == "items" else 1)]
    names = dict(needs)
    return [call_of(chance, names[alias], part, alias, argument) for alias, part in (chance.choice(all_calls) for _ in range(count))] if all_calls else []


def call_of(chance, library, part, alias, argument):
    """An expression of type u64 that uses `part` of `library`, which has the name `alias`."""
    if part == "signs":
        call = chance.choice(signs_of(library)).call(chance, f"{alias}::")
        return f"{call}.bytes().fold({argument}, |h: u64, b| h.rotate_left(5) ^ b as u64)"
    if part == "items":
        return chance.choice(USES_OF_ITEMS).format(p=alias, a=argument)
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


# How the calls of `items` use them. A crate that is to be edited says little more than this of the one below.
USES_OF_ITEMS = [
    'format!("{{:?}}", {p}::Kept::of({a})).len() as u64 + std::mem::size_of::<{p}::Kept>() as u64',
    "match {p}::Way::of({a}) {{ {p}::Way::Stays => 1, {p}::Way::Goes(n) => n as u64, {p}::Way::Turns {{ by }} => by as u64 }}",
    "match {p}::Way::of({a}) {{ {p}::Way::Goes(n) => n as u64, _ => std::mem::size_of::<{p}::Way>() as u64 }}",
    "(u64::from({p}::taken(({a}) as u8, 7u16)) ^ {p}::passes({a}))",
    "{{ use {p}::{{Pick, Seen}}; {p}::Kept::of({a}).seen() ^ {p}::Kept::of({a}).pick() }}",
    "({p}::Seen::seen(&7) ^ {p}::Seen::seen(&vec![{p}::Kept::of({a})]))",  # 7 is a u64, as long as no other number has the trait
    "(u64::from({p}::Kept::of({a})) ^ {p}::Kept::of({a}).to_string().len() as u64)",
    "({p}::rule!({a}) ^ {p}::rule!(two {a}))",
    "{p}::inside({a})",
]


def items(l, inner):
    """What `ITEM_EDITS` change: types, signatures, impls, rules of a macro, and a module with a file of its own."""
    return f"""#[derive(Clone, Debug, Default, PartialEq)] pub struct Kept {{ pub a: u64, pub b: u8 }}
impl Kept {{ pub fn of(x: u64) -> Kept {{ Kept {{ a: x, ..Default::default() }} }} }}
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Way {{ Stays, Goes(u8), Turns {{ by: u16 }} }}
impl Way {{ pub fn of(x: u64) -> Way {{ match x % 3 {{ 0 => Way::Stays, 1 => Way::Goes(x as _), _ => Way::Turns {{ by: x as _ }} }} }} }}
pub fn taken<T: Into<u64> + Copy>(x: T, n: u16) -> u64 {{ let y = x.into(); let y = y as u64 ^ std::mem::size_of_val(&y) as u64; let n: u64 = n.into(); (y.rotate_left(7) ^ n{summed(inner('y'))}) as _ }}
fn passed(x: u64) -> u64 {{ x ^ 90 }}
pub fn passes(x: u64) -> u64 {{ passed(x) }}
pub trait Seen {{ fn seen(&self) -> u64 {{ {l.constant} }} }}
impl Seen for u64 {{ fn seen(&self) -> u64 {{ *self ^ 21 }} }}
impl Seen for Kept {{ fn seen(&self) -> u64 {{ self.a % 97 }} }}
impl<T: Seen> Seen for Vec<T> {{ fn seen(&self) -> u64 {{ self.iter().map(|x| x.seen()).fold(3, u64::wrapping_add) }} }}
pub trait Pick {{ fn pick(self) -> u64; }}
impl Pick for &Kept {{ fn pick(self) -> u64 {{ self.a ^ 33 }} }}
impl From<Kept> for u64 {{ fn from(k: Kept) -> u64 {{ k.a.rotate_left(11) }} }}
impl std::fmt::Display for Kept {{ fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{ write!(f, "<{{}}>", self.a) }} }}
#[macro_export] macro_rules! rule {{ (two $x:expr) => {{ $crate::rule!($x) ^ 2 }}; ($x:expr) => {{ ($x).wrapping_add({l.constant}) }}; }}
mod {l.id}_inner;
pub use {l.id}_inner::inside;"""


def inner_module(constant):
    return f"pub fn inside(x: u64) -> u64 {{ x.wrapping_mul({constant}) ^ file!().rsplit('/').next().map_or(0, |f| f.len() as u64) }}\n"


class Call:
    """One line of a plan. `file`: what it makes, below the folder for all output, without its ending."""

    def __init__(self, kind, name, needs, words, environment=()):
        self.kind, self.name, self.needs, self.words, self.environment = kind, name, needs, words, dict(environment)


def c_library(source):
    """Makes the `.a` file beside a source."""
    subprocess.run(["cc", "-c", "-O1", "-fPIC", source.name, "-o", f"{source.stem}.o"], cwd=source.parent, check=True)
    subprocess.run(["ar", "rcs", f"lib{source.stem}.a", f"{source.stem}.o"], cwd=source.parent, check=True)


class Project:
    def __init__(self, seed, without=(), items=False):
        """`items`: with what `ITEM_EDITS` change. All else is another project then, too."""
        self.chance = chance = random.Random(seed)
        self.seed = seed
        self.has_items = items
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
        if self.has_items:
            l.parts = ["items", *l.parts]
            if "derived" in parts and "derived" not in l.parts and chance.random() < 0.3:
                l.parts.append("derived")
            self.files[f"src/{l.id}_inner.rs"] = inner_module(l.constant)
        # Some only hand on what is below.
        exports = "".join(f"pub use {alias} as below_{alias};\n" for alias, _ in needs if chance.random() < 0.3)
        inner = lambda argument: calls_of(chance, needs, chance.choice([0, 1, 1, 2]), argument)
        self.files[f"src/{l.id}.rs"] = "#![allow(unused, static_mut_refs, macro_expanded_macro_exports_accessed_by_absolute_paths)]\n" + exports + "\n".join((items if p == "items" else PARTS[p][0])(l, inner) for p in l.parts) + "\n"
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
        self.files[f"src/{l.id}_number.txt"] = str(l.constant % 40)
        self.files[f"src/{name}.rs"] = f'fn main() {{ println!("cargo::rerun-if-changed=src/{l.id}_number.txt"); let n: u64 = std::fs::read_to_string("src/{l.id}_number.txt").unwrap().parse().unwrap(); let to = std::env::var("OUT_DIR").unwrap(); std::fs::write(format!("{{to}}/built.rs"), format!("pub const BUILT: &[u64] = &{{:?}};", (0..n).map(|x| x * x).collect::<Vec<_>>())).unwrap(); }}\n'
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
        lines = [f'println!("{k} {{}}", {call});' for k, call in enumerate(calls_of(chance, needs, chance.randint(4, 14) + (12 if self.has_items else 0), "x"))]
        # What a crate makes at one place must not depend on whose code came first.
        lines.insert(chance.randrange(len(lines) + 1), 'println!("record {}", base::record());')
        text = "#![allow(unused)]\n" + ("#[global_allocator] static COUNTS: base::Counts = base::Counts;\n" if counts else "")
        text += f'#[unsafe(no_mangle)] extern "C" fn who_am_i() -> u64 {{ {i} }}\nfn main() {{\n    ' + ("base::be_calm();\n    " if aborts else "")
        text += "std::panic::set_hook(Box::new(|_| ()));\n    let x = std::env::args().count() as u64 + " + str(chance.randrange(1000)) + ";\n    " + "\n    ".join(lines)
        text += '\n    println!("{} {} {} {}", base::who(), base::placed(&[1, 2]), base::record(), base::MADE.load(std::sync::atomic::Ordering::SeqCst) > 0);\n}\n'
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
            c_library(top / "c" / f"{name}.c")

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


# ---- edits ----

NUMBER = re.compile(r"\b\d{3,}\b")


def at_number(put):
    """An edit that writes something else for one of the numbers."""

    def change(text, chance):
        numbers = list(NUMBER.finditer(text))
        if numbers:
            m = chance.choice(numbers)
            return text[: m.start()] + put(m[0]) + text[m.end() :]

    return change


def at_fn(put):
    """The same for the place and the name of a fn."""

    def change(text, chance):
        fns = list(re.finditer(r"\bpub fn (\w+)", text))
        if fns:
            m = chance.choice(fns)
            return text[: m.start()] + put(m[1]) + text[m.end() :]

    return change


def without_bracket(text, chance):
    ends = [m.start() for m in re.finditer(r"[})]", text)]
    if ends:
        at = chance.choice(ends)
        return text[:at] + text[at + 1 :]


def swapped(*pairs):
    """Writes one of the texts that a pair begins with as the other one."""

    def change(text, chance):
        there = [(a, b) for a, b in pairs if a in text]
        if there:
            return text.replace(*chance.choice(there), 1)

    return change


def there_or_not(line):
    """Takes the line out, or puts it at the end."""
    return lambda text, chance: text.replace(line, "", 1) if line in text else text + line


def without_line(*begins):
    def change(text, chance):
        lines = [l for l in text.splitlines(True) if l.startswith(begins)]
        if lines:
            return text.replace(chance.choice(lines), "", 1)

    return change


FIELD = re.compile(r"pub (\w+): ([^,{}]+?)(, | \})")
FIELD_TYPES = ["u8", "u16", "u32", "String", "[u8; 3]", "Option<Box<u8>>"]


def at_field(put):
    """Writes something else for a field of `Kept`, given its name, its type and the sign behind it."""

    def change(text, chance):
        struct = re.search(r"pub struct Kept \{ .*?\}", text)
        fields = list(FIELD.finditer(text, struct.start(), struct.end())) if struct else []
        if fields:
            m = chance.choice(fields)
            return text[: m.start()] + put(chance, *m.groups()) + text[m.end() :]

    return change


def another_result(text, chance):
    m = re.search(r"pub fn taken.*?-> (\w+) \{", text)
    if m:
        return text[: m.start(1)] + chance.choice([t for t in ("u8", "u16", "u32", "u64") if t != m[1]]) + text[m.end(1) :]


def more_parameters(text, chance):
    """Of a fn that only this crate calls, with the call."""
    n = chance.randrange(1, 10**6)
    if "fn passed(x: u64" in text and "{ passed(x" in text and f"m{n}:" not in text:
        return text.replace("fn passed(x: u64", f"fn passed(x: u64, m{n}: u64", 1).replace("{ x ^ ", f"{{ x ^ m{n} ^ ", 1).replace("{ passed(x", f"{{ passed(x, {n}", 1)


def by_type_parameter(text, chance):
    if "Copy>(x: T, n: u16)" in text and "let n: u64 = n.into();" in text:
        return text.replace("Copy>(x: T, n: u16)", "Copy, N: Into<u64>>(x: T, n: N)", 1).replace("let n: u64 = n.into();", "let n = n.into() ^ std::mem::size_of::<N>() as u64 * 50;", 1)


def in_file(change):
    """An edit of the source of a crate alone."""

    def edit(text, file, chance):
        new = change(text[file], chance)
        return {} if new is None else {file: new}

    return edit


def of_module(change):
    """An edit of the module `inner`: CHANGE is given the text of the crate, the name of the module and its file, if it has one."""

    def edit(text, file, chance):
        name = Path(file).stem + "_inner"
        own = next((f for f in (f"src/{name}.rs", f"src/{name}/mod.rs") if f in text), None)
        return change(text, file, name, own, chance) if own else {}

    return edit


def new_module(text, file, chance):
    """With a file; what the crate hands on comes from there now."""
    use = re.search(r"pub use (\w+)::inside;", text[file])
    name = f"{Path(file).stem}_new{chance.randrange(10**6)}"
    return {file: text[file].replace(use[0], f"mod {name};\npub use {name}::inside;", 1), f"src/{name}.rs": inner_module(chance.randrange(100, 999))} if use else {}


def moved_module(text, file, name, own, chance):
    return {own: GONE, f"src/{name}.rs" if own.endswith("mod.rs") else f"src/{name}/mod.rs": text[own]}


def module_twice(text, file, name, own, chance):
    return {f"src/{name}.rs": text[own], f"src/{name}/mod.rs": text[own]}


def module_taken_in(text, file, name, own, chance):
    if f"mod {name};" in text[file] and "mod deeper" not in text[own]:
        return {own: GONE, file: text[file].replace(f"mod {name};", f"mod {name} {{ {text[own].strip()} }}", 1)}
    return {}


def module_below(text, file, name, own, chance):
    if "mod deeper" in text[own]:
        return {f"src/{name}/deeper.rs": f"pub const D: u64 = {chance.randrange(1000, 9999)};\n"}
    return {own: "mod deeper;\n" + text[own].replace("{ x.", "{ (x ^ deeper::D).", 1), f"src/{name}/deeper.rs": "pub const D: u64 = 77;\n"}


CRATE, BASE_FILE, NAMED, READ, C = "crate", "base", "named by a macro", "read by a build script", "C"
GONE = object()
# Per sort of edit: of which files, and what it makes of the text; None if it can't.
EDITS = {
    "number": (CRATE, at_number(lambda n: str(int(n) + 1))),
    "line": (CRATE, lambda text, chance: text.replace("\n", "\n// This moves the lines behind it.\n", 1)),
    "column": (CRATE, at_fn(lambda name: f"/* here */ pub fn {name}")),
    "column of a place": (BASE_FILE, lambda text, chance: text.replace("pub fn placed", "/* here */ pub fn placed", 1)),
    "new fn": (CRATE, lambda text, chance: text + f"\npub fn new_{chance.randrange(10**6)}() -> u64 {{ {chance.randrange(100, 999)} }}\n"),
    "renamed": (CRATE, at_fn(lambda name: f"pub fn {name}_moved")),
    "wrong fn": (CRATE, lambda text, chance: text + f"\npub fn wrong_{chance.randrange(10**6)}() -> u64 {{ \"no number\" }}\n"),
    "wrong type": (CRATE, at_number(lambda n: '("no number")')),
    "wrong name": (CRATE, at_number(lambda n: "nobody_has_this")),
    "wrong syntax": (CRATE, without_bracket),
    "warning": (CRATE, at_number(lambda n: f"{{ let Idle = {n}; Idle }}")),
    "denied": (CRATE, at_number(lambda n: f"{{ let _low: u8 = 300; {n} }}")),
    "denied late": (CRATE, at_number(lambda n: f"([1, 2][7] * 0 + {n})")),
    "wrong constant": (CRATE, at_number(lambda n: f"{{ base::late::<u8>(); {n} }}")),
    "endless": (CRATE, at_number(lambda n: f"{{ base::endless::<u8>(3); {n} }}")),
    "touched": (CRATE, lambda text, chance: text),
    "named file": (NAMED, lambda text, chance: text + "more " if "fn" not in text else at_number(lambda n: str(int(n) + 1))(text, chance)),
    "file gone": (NAMED, lambda text, chance: GONE),
    "file of a build script": (READ, lambda text, chance: str(int(text) + 1)),
    "C library": (C, lambda text, chance: re.sub(r"state = (\d+)", lambda m: f"state = {int(m[1]) + 1}", text)),
}
# With `--items`, for a project that has them: a kind, and what an edit gives for (all texts, the file of a crate, chance): {file: its new text, or GONE}, with nothing in it if it can't.
ITEM_EDITS = {
    "field added": ("type", in_file(swapped(*((f"pub struct Kept {{ ", f"pub struct Kept {{ pub f{i}: {t}, ") for i, t in enumerate(FIELD_TYPES))))),
    "field removed": ("type", in_file(at_field(lambda chance, name, type, end: end.strip(", ")))),
    "field changed": ("type", in_file(at_field(lambda chance, name, type, end: f"pub {name}: {chance.choice([t for t in FIELD_TYPES if t != type])}{end}"))),
    "wrong field": ("type", in_file(swapped(("pub struct Kept { ", "pub struct Kept { pub way: Way, "), ("pub struct Kept { ", "pub struct Kept { pub no: Nobody, ")))),
    "variant added": ("type", in_file(lambda text, chance: text.replace("pub enum Way { ", f"pub enum Way {{ New{chance.randrange(10**6)}, ", 1))),
    "variant removed": ("type", in_file(swapped(("{ Stays, Goes(u8), ", "{ Stays, "), ("Stays, Goes", "Goes")))),
    "variant changed": ("type", in_file(swapped(("Goes(u8)", "Goes(u32)"), ("Goes(u32)", "Goes(u8)"), ("{ by: u16 }", "{ by: u64 }"), ("{ by: u64 }", "{ by: u16 }")))),
    "parameter added": ("signature", in_file(more_parameters)),
    "wrong parameter": ("signature", in_file(swapped(("(x: T, n", "(x: T, more: u8, n")))),
    "parameter of another type": ("signature", in_file(swapped(("pub fn passes(x: u64)", "pub fn passes(x: u32)"), ("(x: T, n: u16)", "(x: T, n: u8)"), ("(x: T, n: u8)", "(x: T, n: u16)")))),
    "result": ("signature", in_file(another_result)),
    "wrong result": ("signature", in_file(swapped(("pub fn passes(x: u64) -> u64", "pub fn passes(x: u64) -> String"), ("pub fn passes(x: u64) -> u64", "pub fn passes(x: u64)")))),
    "bound": ("signature", in_file(swapped(("<T: Into<u64> ", "<T: Into<u128> "), ("<T: Into<u128> ", "<T: Into<u64> ")))),
    "wrong bound": ("signature", in_file(swapped(("+ Copy", "+ Copy + std::fmt::Write"), ("Into<u64> + Copy", "Copy")))),
    "type parameter": ("signature", in_file(by_type_parameter)),
    "wrong type parameter": ("signature", in_file(swapped(("pub fn taken<T", "pub fn taken<U: Default, T")))),
    "new impl": ("impl", in_file(there_or_not("impl Seen for u8 {}\n"))),  # now `seen(&7)` is of no known type
    "impl of a foreign trait": ("impl", in_file(there_or_not("impl Drop for Kept { fn drop(&mut self) { base::note(self.a ^ 5) } }\n"))),
    "impl removed": ("impl", in_file(without_line("impl Seen for Kept", "impl<T: Seen> Seen for Vec", "impl Pick for &Kept"))),
    "impl of a foreign trait removed": ("impl", in_file(without_line("impl From<Kept>", "impl std::fmt::Display for Kept"))),
    "impl changed": ("impl", in_file(swapped(*((a, b) for x, y in (("{ self.a % 97 }", "{ self.a % 89 }"), ("impl Seen for u64 { fn seen(&self) -> u64 { *self ^ 21 } }", "impl Seen for u64 {}"), ("k.a.rotate_left(11)", "k.a ^ 11")) for a, b in ((x, y), (y, x)))))),
    "impl that is chosen": ("impl", in_file(there_or_not("impl Pick for Kept { fn pick(self) -> u64 { self.a ^ 44 } }\n"))),
    "own method that is chosen": ("impl", in_file(there_or_not("impl Kept { pub fn seen(&self) -> u64 { self.a ^ 55 } }\n"))),
    "impl with another bound": ("impl", in_file(swapped(("impl<T: Seen> Seen", "impl<T: Seen + Copy> Seen"), ("impl<T: Seen + Copy> Seen", "impl<T: Seen> Seen")))),
    "wrong impl": ("impl", in_file(lambda text, chance: text + chance.choice(["impl<T: std::fmt::Debug> Seen for T {}\n", "impl Pick for Way {}\n", "impl Seen for Way { fn nobody(&self) {} }\n"]))),
    "rule in front": ("macro", in_file(lambda text, chance: text.replace("macro_rules! rule { ", f"macro_rules! rule {{ ($x:ident) => {{ $x.rotate_left({chance.randrange(1, 60)}) }}; ", 1))),
    "rule changed": ("macro", in_file(swapped(("($x).wrapping_add(", "($x).wrapping_sub("), ("($x).wrapping_sub(", "($x).wrapping_add("), (" ^ 2 }", " ^ 6 }"), (" ^ 6 }", " ^ 2 }")))),
    "rule removed": ("macro", in_file(swapped(("(two $x:expr) => { $crate::rule!($x) ^ 2 }; ", "")))),
    "wrong rule": ("macro", in_file(swapped(("{ ($x).wrapping", "{ nobody($x).wrapping"), ("(two $x:expr)", "(two $x:nothing)")))),
    "procedural macro": ("macro", in_file(swapped(("x.into_iter().count()", "(x.into_iter().count() + 7)"), ("(x.into_iter().count() + 7)", "x.into_iter().count()"), ("all.len())", "all.len() * 3)"), ("all.len() * 3)", "all.len())")))),
    "wrong procedural macro": ("macro", in_file(swapped(('format!("({}u64 + ', 'format!("({}u64 + nobody + '), ("let all: Vec<TokenTree> =", 'if true { panic!("not today") } let all: Vec<TokenTree> =')))),
    "new module": ("module", new_module),
    "module changed": ("module", of_module(lambda text, file, name, own, chance: {own: at_number(lambda n: str(int(n) + 1))(text[own], chance)} if NUMBER.search(text[own]) else {})),
    "module moves": ("module", of_module(moved_module)),
    "module at two places": ("module", of_module(module_twice)),
    "module gone": ("module", of_module(lambda text, file, name, own, chance: {own: GONE})),
    "module taken in": ("module", of_module(module_taken_in)),
    "module below": ("module", of_module(module_below)),
}
LEAST_SHARE = 10  # Of each sort so many edits must make a difference: a tenth of those that were made of a sort on average.
# What makes errors in other crates than the one with the edit.
FAR = re.compile("_moved|base::late|base::endless")
# These come up when code is made, and the first may end the search for others.
WHEN_MADE = {"base::late": "evaluation panicked: too small", "base::endless": "while instantiating `endless`"}
PLACE = re.compile(r":\d+:\d+\b")
# Messages of lints that the edits lead to.
LINTS = re.compile("error: (literal out of range for|this operation will panic at runtime)|warning")


def edit(project, chance):
    """Changes a source as somebody would, with nothing wrong. Gives its name."""
    while True:
        of, change = EDITS[chance.choice(["number", "number", "line", "named file"])]
        file = chance.choice(files_of(project, of) or [None])
        text = file and change(project.files[file], chance)
        if text:
            project.files[file] = text
            (project.top / file).write_text(text)
            return file


def files_of(project, of):
    if of == BASE_FILE:
        return ["src/base.rs"]
    if of == C:
        return [f"c/{name}.c" for name in project.c]
    crates = [f"src/{c.name}.rs" for c in project.calls if f"src/{c.name}.rs" in project.files]
    endings = {NAMED: ("_made.rs", "_text.txt"), READ: ("_number.txt",)}
    return crates if of == CRATE else [f for f in project.files if f.endswith(endings[of])]


class Stays:
    """A process that stays."""

    def __init__(self, project, derust):
        self.told = project.top / "told"
        self.messages = open(self.told, "wb")
        self.process = subprocess.Popen([derust, "x.rs", THREADS], env=environment(project, DERUST_STAY="1"), cwd=project.top, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.messages, text=True)
        self.is_new = True

    def build(self):
        """(exit code, or None if it has ended, and what it said)"""
        before = self.told.stat().st_size
        clock = threading.Timer(SECONDS, self.process.kill)
        clock.start()
        try:
            if not self.is_new:
                self.process.stdin.write("build\n")
                self.process.stdin.flush()
            answer = self.process.stdout.readline().split()
        except BrokenPipeError:
            answer = []
        finally:
            clock.cancel()
        self.is_new = False
        return int(answer[1]) if answer[:1] == ["built"] else None, self.told.read_bytes()[before:].decode(errors="replace")

    def memory(self):
        """MB in use."""
        try:
            return int(re.search(r"VmRSS:\s+(\d+)", Path(f"/proc/{self.process.pid}/status").read_text())[1]) / 1024
        except (OSError, TypeError):
            kept = subprocess.run(["ps", "-o", "rss=", "-p", str(self.process.pid)], capture_output=True, text=True).stdout.strip()
            return int(kept) / 1024 if kept else 0

    def end(self):
        try:
            self.process.stdin.close()
            self.process.wait(10)
        except (BrokenPipeError, subprocess.TimeoutExpired):
            self.process.kill()
            self.process.wait()
        self.messages.close()


def environment(project, **more):
    return {**os.environ, "DERUST_WORLD": str(project.top / "plan"), "RUSTC_BOOTSTRAP": "1", "DERUST_JITTER": str(project.seed), **more}


def messages(text):
    """{file: Counter of its errors and warnings}, each with its first line and all of its places."""
    found = defaultdict(Counter)
    for part in re.split(r"\n(?=(?:error|warning)\b)|\n\n", text):
        first = part.split("\n")[0]
        if re.match(r"(error|warning)\b", part) and not re.search(r"aborting due to|warnings? emitted", first):
            places = [p.rsplit("/", 1)[-1] for p in re.findall(r"(?:-->|:::) (\S+:\d+:\d+)", part)]
            found[places[0].split(":")[0] if places else ""][" ".join([first, *places])] += 1
    return found


class Fault:
    """KIND: CRASH, EXIT, PROGRAM, ERRORS, WARNINGS, AGAIN (building once more gives something else), RESTART (it asks for a new process), DIED. MORE and LESS: messages that only the process
    that stays has, or only the new one."""

    def __init__(self, kind, what, more=(), less=()):
        self.kind, self.what, self.more, self.less = kind, what, Counter(more), Counter(less)
        self.is_ignored = False  # Are the programs those from before the edit?
        self.is_only_table = False  # Do the programs say the same, although they are other files of the same length?
        self.is_silent = False  # Has one of them failed without any error?
        self.is_only_place = False  # Do the messages differ in nothing but lines and columns?
        self.is_only_often = False  # Have both the same messages, but one of them more often?
        self.is_chance = False  # Does a new process that is asked again give the same as the one that stays?
        if more or less:
            only = f"only here: {min(self.more)}" if more else f"missing: {min(self.less)}"
            self.what += f"{sum(self.more.values())} messages too many, {sum(self.less.values())} missing; {only}"


# Faults of today's engine (review/engine.md, findings 1 and 2): what it is, whether a fault is that, and whether every run must meet it (`--known`).
KNOWN = {
    "no lints after an edit within bodies": (lambda f, s: f.kind in ("EXIT", "ERRORS", "WARNINGS") and not f.more and f.less and all(LINTS.match(m) for m in f.less), True),
    # The places that panics name are right, but not those in the table for backtraces.
    "old columns in backtraces": (lambda f, s: f.is_only_table and s.sorts in ({"column"}, {"column of a place"}), True),
    "files that a build script reads are not watched": (lambda f, s: f.is_ignored and s.sorts == {"file of a build script"}, True),
    "C libraries are not watched": (lambda f, s: f.is_ignored and s.sorts == {"C library"}, True),
    "an error that comes up when code is made tells the line from before an edit": (lambda f, s: f.kind == "ERRORS" and f.is_only_place and not f.is_only_often, False),
    # Two threads read it. A new process does that, too.
    "an error is told twice, or once more as `error in a dependency`": (lambda f, s: f.kind in ("ERRORS", "AGAIN") and (f.more or f.less) and f.is_only_often, False),
    # The next two are only looked at with `--items`.
    "a program is one of several by chance, in new processes too": (lambda f, s: f.kind in ("PROGRAM", "AGAIN") and f.is_chance and not f.more and not f.less, False),
    "which errors are told, or how many, changes from run to run, in new processes too": (lambda f, s: f.kind in ("ERRORS", "AGAIN") and f.is_chance, False),
    # `project: crate .. failed: Elsewhere`, and the check that has the error never tells it. Seldom, and a new process does it, too.
    "a build fails and names no error": (lambda f, s: f.kind in ("ERRORS", "AGAIN") and f.is_silent, False),
    # The same words, but nothing is wrong any more.
    "a mended project fails and names no error": (lambda f, s: f.kind == "EXIT" and not f.more and not f.less and "failed: Elsewhere" in f.what, False),
    # An error left the `Mutex` of `other_inst` in pre.rs broken. Seen once in about 6,000 edits.
    "the process ends, as an error has broken a lock": (lambda f, s: f.kind == "DIED" and "pre.rs" in f.what and "PoisonError" in f.what, False),
    "a full table asks for a new process": (lambda f, s: f.kind == "RESTART" and "tables are full" in f.what, False),
}


class Step:
    """What has changed since the last build. `sorts`: names in `EDITS`, or `back`, `older`."""

    def __init__(self, files, sorts):
        self.files, self.sorts = files, sorts

    def __str__(self):
        return f"{', '.join(sorted(self.sorts))} in {', '.join(sorted(self.files))}"


class Row:
    """A row of edits of one project, right and wrong ones, in one process that stays, against new ones: `faults`, and `known`, the names of those in `KNOWN` with how often each was met."""

    def __init__(self, project, args, length, deaf_to=None):
        """`deaf_to`: a planted fault. The only sort of edit here is this one of `ITEM_EDITS`, and the process that stays is told nothing of it."""
        self.args, self.length, self.chance, self.deaf_to = args, length, random.Random(project.seed), deaf_to
        self.sorts = [deaf_to] if deaf_to else [*EDITS, *ITEM_EDITS, "older"] if project.has_items else [*EDITS, "older"]
        self.made, self.changed = Counter(), Counter()  # by sort in `ITEM_EDITS`, of the steps with one edit: all, and those that changed a program or the errors
        self.project = project = project.copy()
        # Of crates that somebody works on all is said.
        for i, c in enumerate(project.calls):
            words = [w for k, w in enumerate(c.words) if w != "--cap-lints" and c.words[k - 1] != "--cap-lints"]
            words += ["--warnings"] if c.kind != "R" else []
            project.calls[i] = Call(c.kind, c.name, c.needs, words, c.environment)
        project.write(project.top)
        (project.top / "plan").write_text(project.plan(project.folder("one")))
        self.text = {**project.files, **{f"c/{name}.c": text for name, text in project.c.items()}}
        self.good = [self.text]  # as it was after each build that succeeded
        self.wrong = False  # Is there an error?
        self.faults, self.known, self.memory, self.edits = [], Counter(), [], []

    def put(self, text):
        """Writes the files that are to be others."""
        project = self.project
        for file in {*text, *self.text}:
            if text.get(file) == self.text.get(file):
                continue
            path = project.top / file
            if file not in text:
                path.unlink()
                continue
            path.parent.mkdir(exist_ok=True)
            path.write_text(text[file])
            if file.startswith("c/"):
                c_library(path)
        self.text = text

    def step(self, goes_back):
        """(what is changed, the texts after it), or None if no edit can be made. `put` has to follow."""
        chance, last = self.chance, self.good[-1]
        if goes_back or self.wrong and chance.random() < 0.7:
            return Step({f for f in {*last, *self.text} if last.get(f) != self.text.get(f)}, {"back"}), last
        text, step = dict(self.text), Step(set(), set())
        several = not self.deaf_to and chance.random() < 0.15
        tries = 0
        while len(step.sorts) < (chance.randint(2, 3) if several else 1):
            tries += 1
            if tries > 1000:
                return None
            sort = chance.choice(self.sorts)
            new = self.item_edit(sort, text) if sort in ITEM_EDITS else self.edit_of_one_file(sort, text, several)
            if not new or not step.files.isdisjoint(new):
                continue
            for file, put in new.items():
                if put is GONE:
                    del text[file]
                else:
                    text[file] = put
            step.files.update(new)
            step.sorts.add(sort)
            if sort == "touched":
                for file in new:
                    os.utime(self.project.top / file)
        return step, text

    def edit_of_one_file(self, sort, text, several):
        """{file: its new text, or GONE}, or None"""
        chance = self.chance
        if sort == "older":
            file, old = chance.choice(files_of(self.project, CRATE)), chance.choice(self.good)
            new = old[file]
        else:
            of, change = EDITS[sort]
            there = [f for f in files_of(self.project, of) if f in text]
            if several and (of in (READ, C) or sort.startswith("column")) or not there:
                return None
            file = chance.choice(there)
            new = change(text[file], chance)
        return None if new is None or new == text[file] and sort != "touched" else {file: new}

    def item_edit(self, sort, text):
        """The same, in the first crate, by chance, in which it can be made."""
        crates = [f for f in files_of(self.project, CRATE) if f == "src/mac.rs" or "pub trait Seen" in text[f]]
        for file in self.chance.sample(crates, len(crates)):
            new = ITEM_EDITS[sort][1](text, file, self.chance)
            if new and any(put != text.get(f) for f, put in new.items()):
                return new

    def new_build(self):
        """What `Stays.build` gives and the programs, by a new process. The files of the other one stay as they are."""
        one, aside = self.project.top / "one", self.project.top / "aside"
        one.rename(aside)
        self.project.folder("one")
        try:
            done = subprocess.run([self.args.derust, "x.rs", THREADS], env=environment(self.project), cwd=self.project.top, capture_output=True, text=True, errors="replace", timeout=SECONDS)
            return done.returncode, done.stderr, self.project.bytes()
        except subprocess.TimeoutExpired:
            return None, "hangs", {}
        finally:
            shutil.rmtree(one)
            aside.rename(one)

    def note(self, faults, number, step):
        """Are all of them known?"""
        new = []
        for f in faults:
            name = next((name for name, (fits, _) in KNOWN.items() if fits(f, step)), None)
            if name:
                self.known[name] += 1
            else:
                new.append(f"{f.kind} after edit {number}, {step}: {f.what}")
            if self.args.verbose:
                print(f"seed {self.project.seed}, edit {number}, {step}: {f.kind} {f.what}{f' (known: {name})' if name else ''}", flush=True)
        self.faults += new
        return not new

    def outputs(self, programs):
        """What PROGRAMS say, which are {name: bytes}."""
        folder = self.project.top / "says"
        folder.mkdir(exist_ok=True)
        for name, made in programs.items():
            (folder / f"{name}-{name}").write_bytes(made)
            (folder / f"{name}-{name}").chmod(0o755)
        for _ in range(5):
            said = self.project.outputs("says")
            if "OSError" not in said.values():
                break
            # "Text file busy": another thread has begun a process while the file was still open for writing here.
            time.sleep(0.2)
        shutil.rmtree(folder)
        return said

    def compared(self, stayed, new, step):
        """The faults of STAYED; both are (exit code, what was said, programs)."""
        if new[0] not in (0, 1):
            return [Fault("CRASH", f"exit code {new[0]} of a new process: {said(new[1])}")]
        ours, theirs = messages(stayed[1]), messages(new[1])
        of = lambda all, kind, files: Counter({m: n for f in files for m, n in all[f].items() if m.startswith(kind)})
        every = {*ours, *theirs}
        a, b = of(ours, "error", every), of(theirs, "error", every)
        if stayed[0] != new[0]:
            return [Fault("EXIT", f"exit code {stayed[0]} and not {new[0]}: {said(new[1] if new[0] else stayed[1])}; ", a - b, b - a)]
        faults = []
        other = [name for name in new[2] if stayed[2].get(name) != new[2][name]] if new[0] == 0 else []
        if other:
            faults.append(Fault("PROGRAM", f"{len(other)} of {len(new[2])} are other files, {other[0]} first"))
            faults[-1].is_ignored = stayed[2] == self.programs
            if any(sort.startswith("column") for sort in step.sorts):
                have_length = all(len(stayed[2].get(name, b"")) == len(new[2][name]) for name in other)
                faults[-1].is_only_table = have_length and self.outputs(stayed[2]) == self.outputs(new[2])
        is_silent = not a or not b
        # If several crates have errors, one may end before another has told its own. It must be one that can have some.
        changed = {f for f in {*self.good[-1], *self.text} if self.good[-1].get(f) != self.text.get(f)}
        is_far = self.project.has_items or "src/mac.rs" in changed or any(FAR.search(self.text.get(f, "")) for f in changed)
        if a and b and (is_far or len(changed) > 1):
            every_text = "".join(self.text.values())
            due = [says for call, says in WHEN_MADE.items() if call in every_text]
            if len(changed) > 1 or sum(every_text.count(call) for call in WHEN_MADE) > 1:
                for told in (ours, theirs):
                    for file, l in told.items():
                        told[file] = Counter({m: n for m, n in l.items() if not any(says in m for says in due)})
            may = every if is_far else {re.sub(r"_(made\.rs|text\.txt|signs\.rs)$", ".rs", f.rsplit("/", 1)[-1]) for f in changed}
            files = {f for f in every if f not in may or of(ours, "error", [f]) and of(theirs, "error", [f])}
            a, b = of(ours, "error", files), of(theirs, "error", files)
        if a != b:
            faults.append(Fault("ERRORS", "", a - b, b - a))
            at_all = [{m for m in l if not m.startswith("error: error in a dependency")} for l in (a, b)]
            faults[-1].is_only_often = at_all[0] == at_all[1]
            faults[-1].is_silent = is_silent
            faults[-1].is_only_place = {PLACE.sub("", m) for m in a} == {PLACE.sub("", m) for m in b}
        # The process that stays warns only of crates that it has compiled again.
        edited = [f.rsplit("/", 1)[-1] for f in step.files] if "touched" not in step.sorts else []
        a, b, near = of(ours, "warning", every), of(theirs, "warning", every), of(theirs, "warning", edited)
        if new[0] == 0 and (a - b or near - a):
            faults.append(Fault("WARNINGS", "", a - b, near - a))
        return faults

    def go(self):
        project, stays, goes_back = self.project, Stays(self.project, self.args.derust), False
        try:
            code, text = stays.build()
            if code != 0:
                self.faults.append(f"INVALID: {code}, {said(text)}")
                return self
            self.programs = project.bytes()  # of the build before
            before = code, text, self.programs  # by a new process
            for number in range(1, self.length + 1):
                time.sleep(0.05)  # a file that was changed just before it was read is read again
                found = self.step(goes_back)
                if not found:
                    break
                step, after = found
                self.edits.append(f"{number}: {step}")
                if self.deaf_to in step.sorts:
                    code, text = stays.build()
                    self.put(after)
                else:
                    self.put(after)
                    code, text = stays.build()
                if code in (None, 75):
                    ends = Fault("DIED" if code is None else "RESTART", said(text) or f"exit {stays.process.poll()}")
                    goes_back = False
                    self.note([ends], number, step)
                    stays.end()
                    stays = Stays(project, self.args.derust)
                    code, text = stays.build()
                stayed = code, text, project.bytes()
                self.memory.append(stays.memory())
                if not self.deaf_to and self.chance.random() < 0.2:
                    once_more = *stays.build(), project.bytes()
                    again = self.compared(once_more, stayed, Step(set(), set()))
                    for f in again:
                        f.is_chance = self.by_chance(f, once_more, step)
                        f.kind = "AGAIN"
                    self.note(again, number, step)
                new = self.new_build()
                self.count(step, before, new)
                before = new
                faults = self.compared(stayed, new, step)
                for f in faults:
                    f.is_chance = self.by_chance(f, stayed, step)
                are_known = self.note(faults, number, step)
                if not are_known:
                    # What comes of it later is no other fault.
                    stays.end()
                    stays = Stays(project, self.args.derust)
                    stays.build()
                self.programs = stayed[2]
                self.wrong = new[0] != 0
                # What it does not know of must not go on to the next edit.
                goes_back = are_known and any(f.kind != "WARNINGS" for f in faults)
                if not self.wrong and not goes_back:
                    self.good.append(self.text)
        finally:
            stays.end()
        return self

    def by_chance(self, fault, stayed, step):
        """Is it chance what new processes make of this text, and could one of them have given what STAYED has?"""
        if self.deaf_to or not self.project.has_items or fault.kind not in ("ERRORS", "PROGRAM"):
            return False
        ours, told = self.errors(stayed), []
        open_programs = set(stayed[2])
        for _ in range(30):
            new = self.new_build()
            if all(f.kind != fault.kind for f in self.compared(stayed, new, step)):
                return True
            told.append(self.errors(new))
            open_programs = {name for name in open_programs if new[2].get(name) != stayed[2][name]}
            # Each program may be one of several, whatever the others are.
            if fault.kind == "PROGRAM" and not open_programs:
                return True
            # Of the errors in one crate each process tells some. Those that all tell must not be missing.
            if fault.kind == "ERRORS" and set.intersection(*told) <= ours <= set.union(*told):
                return True
        return False

    def errors(self, build):
        return {m for l in messages(build[1]).values() for m in l if m.startswith("error")}

    def count(self, step, before, after):
        """Has this edit made a difference? Both are what new processes gave."""
        for sort in step.sorts & {*ITEM_EDITS} if len(step.sorts) == 1 else ():
            errors = [self.errors(build) for build in (before, after)]
            self.made[sort] += 1
            self.changed[sort] += (before[0], errors[0]) != (after[0], errors[1]) or after[0] == 0 and before[2] != after[2]

    def growth(self):
        l = self.memory
        if len(l) < 3:
            return "memory not measured"
        half = len(l) // 2
        return f"memory {l[0]:.0f} MB after the first edit, {l[half]:.0f} after {half + 1}, {l[-1]:.0f} after {len(l)}: {(l[-1] - l[0]) / (len(l) - 1):.1f} MB for each"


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
    if args.edits and only in (None, "EDITS"):
        faults = Row(project, args, args.edits).go().faults
        project.write(project.top)
        if faults:
            return "EDITS", faults[0]


def case(seed, args):
    with tempfile.TemporaryDirectory(prefix=f"project-{seed}-") as folder:
        project = Project(seed, args.without, args.items)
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


def row(seed, args, deaf_to=None):
    with tempfile.TemporaryDirectory(prefix=f"edits-{seed}-") as folder:
        project = Project(seed, args.without, args.items or deaf_to is not None)
        project.top = Path(folder)
        r = Row(project, args, args.edits, deaf_to).go()
        if r.faults and args.keep:
            to = Path(args.keep) / str(seed)
            shutil.rmtree(to, ignore_errors=True)
            shutil.copytree(folder, to, ignore=shutil.ignore_patterns("one", "says"))
            (to / "edits").write_text("\n".join([*r.edits, *r.faults]) + "\n")
        return r


def told_of_items(rows):
    """Prints how many edits of each sort in `ITEM_EDITS` were made and made a difference. True if one did so too seldom."""
    made, changed = sum((r.made for r in rows), Counter()), sum((r.changed for r in rows), Counter())
    least = max(1, sum(made.values()) // len(ITEM_EDITS) // LEAST_SHARE)
    few = [sort for sort in ITEM_EDITS if changed[sort] < least]
    for sort, (kind, _) in ITEM_EDITS.items():
        print(f"{kind}, {sort}: {changed[sort]} of {made[sort]} edits changed a program or the errors{f', and it has to be {least}' if sort in few else ''}")
    return bool(few)


def planted(args):
    """For each sort in `ITEM_EDITS`: is it found out if the process that stays is told nothing of the edits?"""

    def first(sort):
        for seed in range(args.seed, args.seed + args.n):
            r = row(seed, args, deaf_to=sort)
            if r.edits and r.faults:
                return f"{sort}: found in project {seed}, {r.faults[0]}"

    with ThreadPoolExecutor(args.jobs) as pool:
        found = dict(zip(ITEM_EDITS, pool.map(first, ITEM_EDITS)))
    for sort, what in found.items():
        print(what or f"{sort}: NOT FOUND in {args.n} projects")
    print(f"{sum(map(bool, found.values()))} of {len(found)} planted faults were found")
    return not all(found.values())


def only_edits(args):
    known, faults, edits, invalid, rows = Counter(), 0, 0, 0, []
    with ThreadPoolExecutor(args.jobs) as pool:
        for r in pool.map(lambda s: row(s, args), range(args.seed, args.seed + args.n)):
            rows.append(r)
            known += r.known
            faults += len(r.faults) if r.edits else 0
            invalid += not r.edits
            edits += len(r.edits)
            print(f"seed {r.project.seed} ({len(r.project.calls)} calls): {r.growth()}", *r.faults, sep="\n    ", flush=True)
    for name, (_, is_met) in KNOWN.items():
        print(f"known, {known[name]} times: {name}")
        if args.known and is_met and not known[name]:
            print("    It is not there any more: take it out of `KNOWN`.")
            faults += 1
    has_few = args.items and told_of_items(rows)
    print(f"{args.n} projects ({invalid} invalid), {edits} edits: {faults} faults that are not known")
    # Now and then rustc refuses a project, too. Without --only-edits it is asked.
    return faults > 0 or invalid > args.n / 10 or has_few


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("derust", type=os.path.abspath)
    parser.add_argument("-n", type=int, default=20)
    parser.add_argument("-s", "--seed", type=int, default=1)
    parser.add_argument("-j", "--jobs", type=int, default=2, help="projects at a time; a build uses up to 8 threads")
    parser.add_argument("--keep")
    parser.add_argument("--reduce", type=int, nargs="?", const=600, default=0, help="for so many seconds at most (600)")
    parser.add_argument("--edits", type=int, default=4, metavar="N", help="so many edits of each project, against new processes")
    parser.add_argument("--only-edits", action="store_true", help="nothing but these; tells all faults and how the memory grows")
    parser.add_argument("--known", action="store_true", help="with --only-edits: it is a fault, too, if one that is in `KNOWN` for every run is not met")
    parser.add_argument("--items", action="store_true", help="also edits of types, signatures, impls, macros and modules (`ITEM_EDITS`), in other projects")
    parser.add_argument("--planted", action="store_true", help="for each sort in `ITEM_EDITS`: a process that is told nothing of such edits has to be found out")
    parser.add_argument("-v", "--verbose", action="store_true", help="each fault after an edit, also known ones")
    parser.add_argument("--without", type=lambda x: x.split(","), default=[], help=f"parts to leave out: {', '.join(PARTS)}, tests")
    args = parser.parse_args()
    os.environ.setdefault("RUSTUP_AUTO_INSTALL", "0")
    if shutil.disk_usage(tempfile.gettempdir()).free < 2 << 30:
        sys.exit("projectfuzz: less than 2 GB are free: all would fail")
    subprocess.run([args.derust, "--make-std"], capture_output=True, timeout=600)
    if args.planted:
        sys.exit(planted(args))
    if args.only_edits:
        sys.exit(only_edits(args))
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
