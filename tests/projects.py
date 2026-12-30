#!/usr/bin/env python3
"""tests/projects.py DERUST [TIMES] [-j N] [--plan FILE]: small projects, each compiled in one process (docs/design/engine.md) TIMES times (5) by one thread and by N (8), also in other orders.
Each of its programs has to say what it should, and to be the same file every time. Needs nothing but the compiler: a build with debug assertions checks itself by this too."""
import argparse
import os
import random
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

os.environ.setdefault("DERUST_BORROWCK", "no")  # tests/borrowck.py has the tests of the borrow checker

# Per project its crates: name, "lib" or "bin", what it needs, its text, what the program has to print, and maybe more options.
PROJECTS = {
    # A declaration of a library is another fn or static in each program that has one of that name.
    "links": [
        (
            "below",
            "lib",
            [],
            'extern "C" { fn who_am_i() -> i32; static WHOSE: i32; }\n'
            "pub fn who() -> i32 { unsafe { who_am_i() } }\npub fn whose() -> i32 { unsafe { WHOSE } }\n"
            "pub fn any<T: Into<i32>>(x: T) -> i32 { unsafe { who_am_i() + x.into() } }",
            None,
        ),
        *(
            (
                f"p{i}",
                "bin",
                ["below"],
                f'#[no_mangle] extern "C" fn who_am_i() -> i32 {{ {i} }}\n#[no_mangle] static WHOSE: i32 = {i * 100};\n'
                'fn main() { println!("{} {} {}", below::who(), below::whose(), below::any(1u8)); }',
                f"{i} {i * 100} {i + 1}",
            )
            for i in range(1, 9)
        ),
    ],
    # A fn with the ABI of Rust that is declared in one place and defined in another: each call of it led nowhere if both were in the program.
    "declared": [
        (
            "asks",
            "lib",
            [],
            'extern "Rust" { fn answer(x: u64) -> u64; fn turned(x: (u64, u64, u64), s: &str) -> (u64, u64, u64); }\n'
            'pub fn ask() -> String { unsafe { format!("{} {:?}", answer(1), turned((1, 2, 3), "abc")) } }',
            None,
        ),
        *(
            (
                f"d{i}",
                "bin",
                ["asks"],
                f"#[no_mangle] fn answer(x: u64) -> u64 {{ x + {i} }}\n#[no_mangle] fn turned(x: (u64, u64, u64), s: &str) -> (u64, u64, u64) {{ (x.2, x.1 + s.len() as u64, x.0) }}\n"
                'mod own { extern "Rust" { pub fn answer(x: u64) -> u64; pub fn turned(x: (u64, u64, u64), s: &str) -> (u64, u64, u64); } }\n'
                'fn main() { println!("{} {} {:?}", asks::ask(), unsafe { own::answer(5) }, unsafe { own::turned((4, 5, 6), "") }); }',
                f"{i + 1} (3, 5, 1) {i + 5} (6, 5, 4)",
            )
            for i in range(2)
        ),
    ],
    # Fns that C calls back, from several libraries: their code lay in the program in the order in which the libraries were done.
    "calls_back": [
        *(
            (
                f"back{i}",
                "lib",
                [],
                f'#[link(name = "c_{i}", kind = "static")] extern "C" {{ fn c{i}(x: u32) -> u32; static c_num_{i}: u32; }}\n'
                f'#[no_mangle] pub extern "C" fn answer{i}(x: u32) -> u32 {{ x * {i} }}\npub fn f(x: u32) -> u32 {{ unsafe {{ c{i}(x) + c_num_{i} }} }}',
                None,
            )
            for i in range(1, 6)
        ),
        ("all_back", "bin", [f"back{i}" for i in range(1, 6)], 'fn main() { println!("' + "{} " * 5 + '", ' + ", ".join(f"back{i}::f(2)" for i in (3, 1, 5, 2, 4)) + "); }", "17 13 21 15 19"),
    ],
    # The file is edited while the compiler stays, see `EDITS`.
    "late_text": [
        ("late_text", "lib", [], 'macro_rules! text { ($x:expr) => { include_str!(concat!($x, "_text.txt")) } }\npub fn text() -> &\'static str { text!("late") }', None),
        ("says_text", "bin", ["late_text"], 'fn main() { println!("{}", late_text::text()); }', "one"),
    ],
    # Parts of the library that nobody could know of before: the process begins anew with them.
    "more_of_std": [
        ("names_test", "lib", [], '#![feature(test)]\nextern crate test; pub fn same(x: u32) -> u32 { test::black_box(x) }', None),
        ("asks_test", "bin", ["names_test"], 'extern crate proc_macro; fn main() { println!("{} {}", names_test::same(3), proc_macro::is_available()); }', "3 false"),
    ],
    # What the library does with too large numbers is for each program to say, also where it asks for that itself, as `pow`.
    "overflow": [
        (
            f"o{i}",
            "bin",
            [],
            'fn main() { let x = std::hint::black_box(200u8); let r = std::panic::catch_unwind(|| (x.pow(3), [x, 100].iter().sum::<u8>())); println!("{:?}", r.ok()); }',
            ["None", "Some((0, 44))"][i % 2],
            ["-C", f"overflow-checks={'off' if i % 2 else 'on'}"],
        )
        for i in range(4)
    ],
    # Each crate has its own checks for overflow: its fns have them wherever they are called, but for those that are made in the program, generic or `#[inline]`. What they say is what rustc makes them say.
    "own_checks": [
        *(
            (
                f"checks_{on}",
                "lib",
                [],
                "#[inline(never)] pub fn plain(x: u8) -> u8 { x + 255 }\n#[inline(never)] pub fn wide(x: u128) -> u128 { x + !0 }\n#[inline(never)] pub fn negated(x: i128) -> i128 { -x }\n"
                "pub fn any<T: Into<u8>>(x: T) -> u8 { x.into() + 255 }\n#[inline] pub fn small(x: u8) -> u8 { x + 255 }\npub fn closure(x: u8) -> u8 { [x].iter().map(|x| x + 255).sum() }",
                None,
                ["-C", f"overflow-checks={on}"],
            )
            for on in ("on", "off")
        ),
        *(
            (
                f"calls_{on}",
                "bin",
                ["checks_on", "checks_off"],
                "use std::panic::catch_unwind as c;\nfn main() { std::panic::set_hook(Box::new(|_| ()));\n"
                + "".join(
                    f'println!("{{}}{{}}{{}}{{}}{{}}{{}}", c(|| {k}::plain(1)).is_ok() as u8, c(|| {k}::wide(1)).is_ok() as u8, c(|| {k}::negated(i128::MIN)).is_ok() as u8, c(|| {k}::any(1)).is_ok() as u8, '
                    f"c(|| {k}::small(1)).is_ok() as u8, c(|| {k}::closure(1)).is_ok() as u8);\n"
                    for k in ("checks_on", "checks_off")
                )
                + "}",
                {"on": "000000\n111111", "off": "000110\n111111"}[on],
                ["-C", f"overflow-checks={on}"],
            )
            for on in ("on", "off")
        ),
    ],
    # The only impl of a trait is for all types: a constant from it can be a pattern. The impls of a library were counted twice.
    "only_impl": [
        (
            "tag",
            "lib",
            [],
            "pub trait Tag { const TAG: usize; }\nimpl<T> Tag for T { const TAG: usize = 10; }\npub fn tagged<T>(a: usize) -> bool { matches!(a, <T as Tag>::TAG) }",
            None,
        ),
        ("asks_tag", "bin", ["tag"], 'fn main() { println!("{} {}", tag::tagged::<u8>(10), tag::tagged::<u8>(1)); }', "true false"),
    ],
    # Many crates at once enter items and impls in the same lists, and ask for them.
    "lists": [
        ("base", "lib", [], "pub trait Shown { fn shown(&self) -> u32; fn len(&self) -> u32 { self.shown() } }", None),
        *(
            (
                f"l{i}",
                "lib",
                ["base"],
                "".join(
                    f"pub struct S{k}(pub u32);\nimpl base::Shown for S{k} {{ fn shown(&self) -> u32 {{ self.0 + {k} }} }}\n"
                    f"impl base::Shown for Box<S{k}> {{ fn shown(&self) -> u32 {{ (**self).shown() * 2 }} }}\n"
                    f"pub trait T{k} {{ fn shown_{k}(&self) -> u32; fn push(&self) -> u32 {{ self.shown_{k}() + 1 }} }}\n"
                    f"impl T{k} for S{k} {{ fn shown_{k}(&self) -> u32 {{ base::Shown::len(self) }} }}\n"
                    for k in range(40)
                )
                + "pub fn sum() -> u32 { use base::Shown; let mut v = Vec::new(); v.push(0);\n"
                + "".join(f"v.push(S{k}(1).push() + Box::new(S{k}(1)).shown());\n" for k in range(40))
                + "v.iter().sum() }",
                None,
            )
            for i in range(24)
        ),
        (
            "sums",
            "bin",
            [f"l{i}" for i in range(24)],
            "fn main() { println!(\"{}\", " + " + ".join(f"l{i}::sum()" for i in range(24)) + "); }",
            str(24 * sum((1 + k) + 1 + 2 * (1 + k) for k in range(40))),
        ),
    ],
    # Macros by many paths, and expansions while other crates are read.
    "macros": [
        *(
            (
                f"m{i}",
                "lib",
                [f"m{i - 1}"] if i % 6 else [],
                f"#[macro_export] macro_rules! add{i} {{ ($x:expr) => {{ {{ #[allow(unused_parens)] let y = ($x); y + {i} }} }} }}\n"
                + (f"pub use m{i - 1}::add{i - 1} as before;\n" if i % 6 else "")
                + "mod inner { #[allow(unused_imports)] pub(crate) use crate::own; }\n"
                + "#[macro_export] macro_rules! own { ($($x:expr),*) => { 0 $(+ $x)* } }\n"
                + "".join(f"pub fn f{k}() -> u32 {{ inner::own!(add{i}!({k}), {'before!(1)' if i % 6 else '1'}) }}\n" for k in range(30))
                + "pub fn sum() -> u32 { " + " + ".join(f"f{k}()" for k in range(30)) + " }",
                None,
            )
            for i in range(24)
        ),
        (
            "calls",
            "bin",
            [f"m{i}" for i in range(24)],
            "fn main() { println!(\"{}\", " + " + ".join(f"m{i}::sum()" for i in range(24)) + "); }",
            str(sum(k + i + (1 + i - 1 if i % 6 else 1) for i in range(24) for k in range(30))),
        ),
    ],
    # What the options say of lints and names in `cfg` is for one crate, whoever comes first: `;` behind an expression in a macro is an error, but not in what cargo
    # takes from a registry, and only one crate knows the name `there`.
    "options": [
        (
            f"o{i}",
            "lib",
            [],
            "macro_rules! last { ($x:expr) => { $x }; ($x:expr, $($y:expr),+) => { u32::max($x, last!($($y),*)); }; }\n"
            "pub fn f() -> u32 { let _ = cfg!(there); last!(1, 2, 3) }"
            if i % 2
            else "#![deny(warnings)]\npub fn f() -> u32 { let _ = cfg!(there); 4 }",
            None,
            ["--cap-lints", "allow"] if i % 2 else ["--check-cfg", "cfg(there)"],
        )
        for i in range(8)
    ]
    + [("all", "bin", [f"o{i}" for i in range(8)], "fn main() { println!(\"{}\", " + " + ".join(f"o{i}::f()" for i in range(8)) + "); }", "28")],
    # A crate that is given and never named, as those for tests only: rustc does not even load it. Its impls leave open which type is meant, so another go is without it.
    "unnamed": [
        ("other", "lib", [], "pub struct V(pub u32);\nimpl PartialEq<V> for u32 { fn eq(&self, o: &V) -> bool { *self == o.0 } }", None),
        ("near", "lib", [], "pub fn some() -> Vec<u32> { (0..1000).collect() }", None),
        ("names", "bin", ["other"], 'fn main() { println!("{}", 5u32 == other::V(5)); }', "true"),
        ("not", "bin", ["other", "near"], 'fn main() { assert_eq!(near::some().iter().sum::<u32>(), (0..1000).sum()); println!("same"); }', "same"),
    ],
    # `Self::L { .. }` in an impl of a trait: whether that is a variant was asked with a number that is no type. Alone nothing was found; here it was read far behind the table of types (clap, nu-ansi-term).
    "variants": [
        ("near", "lib", [], "pub enum E<S> { T, L { u: S } }\nimpl<S: Clone> Clone for E<S> { fn clone(&self) -> Self { match self { Self::L { u } => Self::L { u: u.clone() }, Self::T => Self::T } } }", None),
        ("clones", "bin", ["near"], 'use near::E; struct W(E<u32>); trait Make { type Out; fn make(&self) -> Self::Out; } struct P { x: u32 }\nimpl Make for W { type Out = P; fn make(&self) -> P { match self.0.clone() { E::L { u } => Self::Out { x: u }, E::T => Self::Out { x: 0 } } } }\nfn main() { println!("{}", W(E::L { u: 5 }).make().x); }', "5"),
    ],
    # The body of `join` for `str` comes from the image of the library, and the closures in it were looked for by the program, which with other options takes nothing from there (clap).
    "second_body": [
        ("words", "lib", [], "pub fn both() -> Vec<String> { vec![String::from(\"a\"), String::from(\"b\")] }", None),
        ("aborts", "bin", ["words"], 'fn main() { println!("{}", words::both().join(", ")); }', "a, b", ["-C", "panic=abort"]),
    ],
    # `twice` is asked for by the C library alone, and is of a crate that the program does not call (mlua, rustls).
    "asked_by_c": [
        ("gives", "lib", [], "#[no_mangle] pub extern \"C\" fn twice(x: u32) -> u32 { x * 2 }", None),
        ("binds", "lib", ["gives"], 'use gives as _;\n#[link(name = "part", kind = "static")] extern "C" { fn four(x: u32) -> u32; }\npub fn f(x: u32) -> u32 { unsafe { four(x) } }', None),
        ("calls", "bin", ["binds"], 'fn main() { println!("{}", binds::f(3)); }', "12"),
        ("too", "bin", ["binds"], 'fn main() { println!("{}", binds::f(4)); }', "16"),
        # At the same time, another library: each program has a list of its own of what it has read (bat).
        ("others", "lib", ["gives"], 'use gives as _;\n#[link(name = "more", kind = "static")] extern "C" { fn nine() -> u32; }\npub fn f() -> u32 { unsafe { nine() } }', None),
        *((f"nine{i}", "bin", ["others"], 'fn main() { println!("{}", others::f()); }', "18") for i in range(4)),
    ],
    # Rows are given by the length of the text, and a macro can make any number of little: then the crate is read again with more of them (faer, glam).
    "outgrown": [
        (
            "many",
            "lib",
            [],
            "macro_rules! ten { ($m:ident $($x:tt)*) => { $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} $m!{$($x)*} } }\n"
            "macro_rules! one { () => { const _: () = (); } }\nten!{ten ten ten ten one}\npub struct Behind(pub u32);\nimpl Behind { pub fn f(&self) -> u32 { self.0 + 1 } }",
            None,
        ),
        ("few", "lib", ["many"], "pub fn g() -> u32 { many::Behind(4).f() }", None),
        ("asks", "bin", ["few", "many"], 'fn main() { println!("{} {}", few::g(), many::Behind(1).f()); }', "5 2"),
    ],
    # What allocates calls the allocator of its program, or is taken into code that does: a program had that of whoever made code first, and nothing said so (parquet).
    "allocators": [
        ("counts", "lib", [], "use std::{alloc::{GlobalAlloc, Layout, System}, sync::atomic::{AtomicUsize, Ordering::Relaxed}};\npub struct Counts; pub static N: AtomicUsize = AtomicUsize::new(0);\nunsafe impl GlobalAlloc for Counts { unsafe fn alloc(&self, l: Layout) -> *mut u8 { N.fetch_add(1, Relaxed); System.alloc(l) } unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) } }", None),
        ("has", "lib", ["counts"], "#[global_allocator] static A: counts::Counts = counts::Counts;", None),
        ("words", "lib", [], "pub fn words() -> usize { let v: Vec<String> = (0..100).map(|x| x.to_string()).collect(); v.len() }", None),
        *((f"none{i}", "bin", ["words", "counts"], 'fn main() { let v: Vec<String> = (0..100).map(|x| x.to_string()).collect(); println!("{} {} {}", v.len(), words::words(), counts::N.load(std::sync::atomic::Ordering::Relaxed)); }', "100 100 0") for i in range(3)),
        *((f"lib{i}", "bin", ["words", "counts", "has"], 'use has as _; fn main() { let v: Vec<String> = (0..100).map(|x| x.to_string()).collect(); println!("{} {} {}", v.len(), words::words(), counts::N.load(std::sync::atomic::Ordering::Relaxed) >= 200); }', "100 100 true") for i in range(3)),
        *((f"own{i}", "bin", ["words"], 'use std::{alloc::{GlobalAlloc, Layout, System}, sync::atomic::{AtomicUsize, Ordering::Relaxed}};\npub struct Counts; pub static N: AtomicUsize = AtomicUsize::new(0);\nunsafe impl GlobalAlloc for Counts { unsafe fn alloc(&self, l: Layout) -> *mut u8 { N.fetch_add(1, Relaxed); System.alloc(l) } unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) } }\n#[global_allocator] static A: Counts = Counts; fn main() { let v: Vec<String> = (0..100).map(|x| x.to_string()).collect(); println!("{} {} {}", v.len(), words::words(), N.load(Relaxed) >= 200); }', "100 100 true") for i in range(3)),
    ],
    # A file whose name a macro puts together in a body is found to be needed when the bodies of a library are checked, or when a program makes code of them: nobody reads that library again (wgpu).
    "late_files": [
        ("tells", "lib", [], 'macro_rules! file { ($($x:tt)*) => { include_str!(concat!($($x)*, ".txt")) } }\nmacro_rules! twice { ($x:tt) => { (file!("late", "_", $x), include_bytes!(concat!("late_", $x, ".txt"))) } }\n'
         'pub fn plain() -> usize { let (a, b) = twice!("one"); a.len() + b.len() }\npub fn of<T: Default + Into<u64>>() -> u64 { let (a, _) = twice!("two"); a.len() as u64 + T::default().into() }', None),
        *((f"told{i}", "bin", ["tells"], 'fn main() { println!("{} {}", tells::plain(), tells::of::<u32>()); }', "8 6") for i in range(3)),
    ],
    # Tables from files, in constants that a macro of another crate makes: each go finds one of them, and with only the last one known it went round in a circle (rustpython-parser).
    "tables": [
        (
            "makes",
            "lib",
            [],
            "#[macro_export] macro_rules! property { ($name:ident $at:ident, $path:expr) => { pub struct $name; impl $name { pub fn of(x: usize) -> u32 { const TABLE: &[u32] = include!($path); TABLE[x] } } "
            "pub fn $at(x: usize) -> u32 { $name::of(x) } } }",
            None,
        ),
        (
            "tables",
            "lib",
            ["makes"],
            "macro_rules! row { ($x:literal..=$y:literal) => { $x + $y } }\n" + "".join(f'makes::property! {{ P{i} at{i}, "in/table_{i}.rsv" }}\n' for i in range(6)),
            None,
        ),
        ("sums", "bin", ["tables", "makes"], 'fn main() { println!("{}", ' + " + ".join(f"tables::at{i}({i % 2})" for i in range(6)) + "); }", str(sum((i + 1 if i % 2 == 0 else 7) for i in range(6)))),
    ],
    # A build script finds a jobserver that is there: with the one of the cargo that made the plan `make` did one thing after the other (jemalloc in fd-find). With one
    # thread it has nothing to give, so first something is put in.
    "jobs": [
        (
            "script",
            "bin",
            [],
            'use std::io::{Read, Write};\nfn main() { let l = std::env::var("CARGO_MAKEFLAGS").unwrap(); let l = l.split("--jobserver-auth=").nth(1).unwrap(); let (r, w) = l.split_once(\',\').unwrap(); '
            'let mut b = [b\'+\']; std::fs::OpenOptions::new().write(true).open(format!("/dev/fd/{w}")).unwrap().write_all(&b).unwrap(); '
            'std::fs::File::open(format!("/dev/fd/{r}")).unwrap().read_exact(&mut b).unwrap(); }',
            None,
        ),
        ("ran", "run", ["script"], None, None),
        ("last", "bin", ["ran"], 'fn main() { println!("done"); }', "done"),
    ],
    # cargo names files from the folder of the package: from there, too, a file in an attribute is looked for, not from where the compiler began (clap).
    "doc_files": [
        ("words", "lib", [], "#![doc = include_str!(\"words.md\")]\n#[doc = include_str!(\"words.md\")]\npub fn f() -> usize { include_str!(\"words.md\").len() }", None),
        ("reads", "bin", ["words"], 'fn main() { println!("{}", words::f()); }', "6"),
    ],
    # Machine code is for programs that make it in the same way. That of one with `panic=abort` cleans nothing up, and `sorts` was missing in the output of the other.
    "ways": [
        (
            "b",
            "lib",
            [],
            'pub struct Told(pub &\'static str);\nimpl Drop for Told { fn drop(&mut self) { print!("{} ", self.0); } }\n'
            'pub fn sorts(n: u32) -> u32 { let _t = Told("sorts"); let mut v: Vec<(u32, String)> = (0..n).map(|x| (n - x, x.to_string())).collect(); '
            'v.sort_by(|a, b| if a.0 == 3 { panic!() } else { a.0.cmp(&b.0) }); v[0].0 }\n'
            'pub fn each<T>(v: Vec<T>, f: impl Fn(T)) { v.into_iter().for_each(|x| { let _t = Told("item"); f(x) }) }',
            None,
        ),
        *(
            (
                f"u{i}",
                "bin",
                ["b"],
                'fn main() { println!("{}", std::panic::catch_unwind(|| b::sorts(30)).is_err()); '
                'println!("{}", std::panic::catch_unwind(|| b::each(vec![1, 2], |x| if x == 2 { panic!() })).is_err()); }',
                "sorts true\nitem item true",
                ["-C", f"opt-level={i % 2 * 3}"],
            )
            for i in range(4)
        ),
        *(
            (f"a{i}", "bin", ["b"], "fn main() { b::each(vec![1], |_| ()); if std::env::args().count() > 5 { b::sorts(30); } }", "item", ["-C", "panic=abort"])
            for i in range(4)
        ),
    ],
}


# What is edited while the compiler stays: the crate, the text and what comes in its place, and what each program says then. Code that was made in any way is made anew.
EDITS = {
    # A file whose name a macro makes is read when a body asks for it.
    "late_text": ("late_text.txt", "one", "three", {"says_text": "three"}),
    "ways": ("b", 'Told("sorts")', 'Told("sorted")', {**{f"u{i}": "sorted true\nitem item true" for i in range(4)}, **{f"a{i}": "item" for i in range(4)}}),
}
# Files beside the crates of a project.
FILES = {
    "late_text": {"late_text.txt": "one"},
    "doc_files": {"words.md": "words\n"}, "late_files": {"late_one.txt": "one\n", "late_two.txt": "twice\n"}, "tables": {f"in/table_{i}.rsv": f"&[(row!({i}..=1)), 7]" for i in range(6)}}
# What a project needs of C: static libraries, the name and the text of each.
C = {
    "calls_back": [(f"c_{i}", f"unsigned answer{i}(unsigned); unsigned c_num_{i} = 10; unsigned c{i}(unsigned x) {{ return answer{i}(x) + 1; }}") for i in range(1, 6)],
    "asked_by_c": [
        ("part", "unsigned twice(unsigned); unsigned four(unsigned x) { return twice(twice(x)); }"),
        ("more", "unsigned twice(unsigned); unsigned v[3] = {4, 5}; static unsigned sum(void) { return v[0] + v[1]; } unsigned nine(void) { return twice(sum()); }"),
    ]
}


def c_library(name, text, at):
    """Makes `lib{name}.a` in `at`. Is there a compiler for that?"""
    cc = shutil.which("cc") or shutil.which("clang")
    if not cc or not shutil.which("ar"):
        return False
    (at / f"{name}.c").write_text(text)
    subprocess.run([cc, "-c", "-O1", f"{name}.c", "-o", f"{name}.o"], cwd=at, check=True)
    subprocess.run(["ar", "rcs", f"lib{name}.a", f"{name}.o"], cwd=at, check=True)
    return True


def plan(crates, at):
    """The text of the plan for `DERUST_WORLD`, the crates written to `at`."""
    lines, number = [], {c[0]: i for i, c in enumerate(crates)}
    below = {}
    for name, kind, needs, text, _, *more in crates:
        if kind == "run":
            # A build script, with what cargo said when the plan was made.
            old = "\x1eCARGO_MAKEFLAGS=-j --jobserver-fds=997,998 --jobserver-auth=997,998"
            lines.append("\x1f".join(["R", str(number[needs[0]]), "\x1d" + str(at), old, f"{at}/{needs[0]}-{needs[0]}"]))
            below[name] = [needs[0], *below[needs[0]]]
            continue
        (at / f"{name}.rs").write_text(text)
        below[name] = sorted({n for d in needs for n in [d, *below[d]]}, key=number.get)
        words = ["--crate-name", name, "--edition=2021", f"{name}.rs", "--crate-type", kind, "--out-dir", str(at)]
        words += ["--emit=metadata,link" if kind == "lib" else "--emit=link", "-C", f"metadata={name}", "-C", f"extra-filename=-{name}"]
        words += [w for options in more for w in options]
        words += ["-L", f"dependency={at}", "-L", f"native={at}", *(w for d in needs if d != "ran" for w in ("--extern", f"{d}={at}/lib{d}-{d}.rmeta"))]
        head = ["L" if kind == "lib" else "P", " ".join(str(number[n]) for n in below[name])]
        lines.append("\x1f".join([*head, "\x1d" + str(at), *words]))
    return "\n".join(lines) + "\n"


def shuffled(plan, seed):
    """The same calls in another order, each still behind those that it needs."""
    lines = [x.split("\x1f") for x in plan.split("\n") if x]
    needs = [{int(n) for n in x[1].split()} for x in lines]
    chance, order = random.Random(seed), []
    while len(order) < len(lines):
        order.append(chance.choice([i for i in range(len(lines)) if i not in order and needs[i] <= set(order)]))
    place = {old: new for new, old in enumerate(order)}
    return "".join("\x1f".join([lines[i][0], " ".join(str(place[n]) for n in sorted(needs[i])), *lines[i][2:]]) + "\n" for i in order)


def build(derust, file, options):
    """Compiles all of a plan. What went wrong, or nothing."""
    env = {**os.environ, "DERUST_WORLD": str(file), "RUSTC_BOOTSTRAP": "1"}  # for `-Z`
    try:
        r = subprocess.run([derust, "x.rs", *options], env=env, capture_output=True, text=True, errors="replace", timeout=120)
    except subprocess.TimeoutExpired:
        return "hangs"
    said = r.stderr + r.stdout
    if r.returncode != 0 or "panicked at" in said:
        at = max(said.find("panicked at") - 80, 0)
        return f"exit {r.returncode}\n{said[at:at + 600]}"


def compare(name, programs, first):
    """`programs`: (file, what it has to print or None). `first` keeps the files of the first time."""
    bad = []
    for file, says in programs:
        if not file.exists():
            bad.append(f"{name}: {file.name} is not there")
            continue
        if says is not None:
            out = subprocess.run([file], capture_output=True, text=True, timeout=10).stdout.strip()
            if out != says:
                bad.append(f"{name}: {file.name} says {out!r}, not {says!r}")
        if first.setdefault(file, file.read_bytes()) != file.read_bytes():
            bad.append(f"{name}: {file.name} is another file than the first time")
    return bad


def rounds(derust, name, at, programs, times, threads):
    """The first time with one thread, then in other orders of crates, bodies and the code that a program needs, and with
    `threads`: always the same files. What depends on the order is found by one thread as well, and that each time."""
    usual = (at / "plan").read_text()
    bad, first = [], {}
    for n in range(times):
        for file, _ in programs:
            file.unlink(missing_ok=True)
        way = [["-j1"], ["-j1", "-Z", f"body-order={n}"], [threads], [threads, "-Z", f"body-order={n}"]][n % 4]
        (at / "plan").write_text(shuffled(usual, n) if n % 4 in (1, 3) else usual)
        wrong = build(derust, at / "plan", way)
        bad += [f"{name}, {' '.join(way)}: {x}" for x in ([wrong] if wrong else compare(name, programs, first))]
    return bad


def run(derust, name, crates, times, threads):
    with tempfile.TemporaryDirectory() as d:
        at = Path(d)
        if not all(c_library(*x, at) for x in C.get(name, [])):
            print(f"projects: {name} is left out, there is no C compiler")
            return []
        write_files(name, at)
        (at / "plan").write_text(plan(crates, at))
        programs = [(at / f"{c[0]}-{c[0]}", c[4]) for c in crates if c[1] == "bin"]
        bad = rounds(derust, name, at, programs, times, threads)
    return bad + (edited(derust, name, crates, threads) if name in EDITS else [])


def write_files(name, at):
    """The files beside the crates of project `name`."""
    for file, text in FILES.get(name, {}).items():
        (at / file).parent.mkdir(exist_ok=True)
        (at / file).write_text(text)


def edited(derust, name, crates, threads):
    """Builds, edits, and builds again in the same process."""
    crate, old, new, says = EDITS[name]
    with tempfile.TemporaryDirectory() as d:
        at = Path(d)
        (at / "plan").write_text(plan(crates, at))
        write_files(name, at)
        env = {**os.environ, "DERUST_WORLD": str(at / "plan"), "DERUST_STAY": "1"}
        said = open(at / "said", "w+")
        with subprocess.Popen([derust, "x.rs", threads], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=said, text=True) as p:
            clock = threading.Timer(60, p.kill)
            clock.start()

            def built(which):
                """Why that build failed, if it did."""
                answer = p.stdout.readline().strip()
                return [] if answer.startswith("built 0 ") else [f"{name}, staying: {which} fails: {answer or 'no answer'}; {(at / 'said').read_text()[-500:]}"]

            bad = built("the first build")
            file = at / (crate if "." in crate else f"{crate}.rs")
            text = file.read_text()
            assert old in text
            time.sleep(0.05)  # A file that was changed just before it was read is read again.
            file.write_text(text.replace(old, new))
            for _ in range(2):  # The second time there is nothing to do.
                p.stdin.write("build\n")
                p.stdin.flush()
                bad = bad or built("the build after an edit")
            p.stdin.close()
            p.wait()
            clock.cancel()
        for program, right in says.items() if not bad else []:
            out = subprocess.run([at / f"{program}-{program}"], capture_output=True, text=True, timeout=10).stdout.strip()
            if out != right:
                bad.append(f"{name}, after an edit: {program} says {out!r}, not {right!r}")
        return bad


def stays(derust, threads):
    """What a process that stays has to see besides edits: a program that is gone, a file that a module could be in as well, another plan."""
    crates = [("m", "lib", [], "pub mod part;", None), ("says", "bin", ["m"], 'fn main() { println!("{}", m::part::N); }', "1")]
    bad = []
    with tempfile.TemporaryDirectory() as d:
        at = Path(d)
        (at / "plan").write_text(plan(crates, at))
        (at / "part.rs").write_text("pub const N: u8 = 1;")
        env = {**os.environ, "DERUST_WORLD": str(at / "plan"), "DERUST_STAY": "1"}
        with subprocess.Popen([derust, "x.rs", threads], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True) as p:
            clock = threading.Timer(60, p.kill)
            clock.start()

            def expect(what, code, ask=True):
                if ask:
                    p.stdin.write("build\n")
                    p.stdin.flush()
                answer = p.stdout.readline().split()
                if answer[:2] != ["built", str(code)]:
                    bad.append(f"staying, {what}: {' '.join(answer)!r}, not {code}")

            expect("the first build", 0, ask=False)
            (at / "says-says").unlink()
            expect("the program was gone", 0)
            if not (at / "says-says").exists():
                bad.append("staying: a program that was gone is not made again")
            (at / "part").mkdir()
            (at / "part" / "mod.rs").write_text("pub const N: u8 = 2;")
            expect("two files for a module", 1)
            (at / "part.rs").unlink()
            expect("the other one alone", 0)
            says = subprocess.run([at / "says-says"], capture_output=True, text=True).stdout.strip()
            if says != "2":
                bad.append(f"staying, after a module moved: says {says!r}, not '2'")
            (at / "plan").write_text(plan(crates[:1], at))
            expect("another plan", 75)
            p.stdin.close()
            p.wait()
            clock.cancel()
    return bad


def run_plan(derust, file, times, threads):
    """A plan that was made from a build by cargo. In it `@OUT@` stands for the directory for all that is made."""
    with tempfile.TemporaryDirectory() as d:
        at = Path(d)
        text = Path(file).read_text().replace("@OUT@", d)
        (at / "plan").write_text(text)
        programs = []
        for line in filter(None, text.split("\n")):
            words = line.split("\x1f")
            for w in [*words, *(w.partition("=")[2] for w in words if w.startswith("\x1eOUT_DIR="))]:
                if w.startswith(d) and not w.endswith(".rs"):
                    (Path(w) if words[0] != "R" or w != words[2] else Path(w).parent).mkdir(parents=True, exist_ok=True)
            if words[0] == "P":
                option = {words[i]: words[i + 1] for i in range(len(words) - 1)}
                extra = next((w.partition("=")[2] for w in words if w.startswith("extra-filename=")), "")
                name = option["--crate-name"] + extra
                if option.get("--crate-type") == "proc-macro":
                    name = f"lib{name}.{'dylib' if sys.platform == 'darwin' else 'so'}"
                programs.append((Path(option["--out-dir"]) / name, None))
        return rounds(derust, Path(file).stem, at, programs, times, threads)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("derust", type=os.path.abspath)
    parser.add_argument("times", type=int, nargs="?", default=5)
    parser.add_argument("-j", default="8", help="threads")
    parser.add_argument("--plan", action="append", default=[], help="a plan to be compiled in place of the small projects")
    args = parser.parse_args()
    threads = f"-j{args.j}"
    if args.plan:
        bad = [b for p in args.plan for b in run_plan(args.derust, p, args.times, threads)]
    else:
        bad = [b for name, crates in PROJECTS.items() for b in run(args.derust, name, crates, args.times, threads)]
        bad += stays(args.derust, threads)
    for b in bad[:12]:
        print("BAD", b)
    print(f"projects: {len(args.plan or PROJECTS)} projects {args.times} times, {len(bad)} bad")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
