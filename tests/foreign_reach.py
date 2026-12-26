#!/usr/bin/env python3
"""tests/foreign_reach.py COMPILER: who pays for foreign macros.

A program that uses `plain` and `serious` has both put together in one image, where `plain` is compiled again on top of
`serious`. That one uses a crate of macros, `plain` does not: the walk that calls foreign macros in their order must not
run for it, only because a word in it is also the name of such a macro. For uom below gix, in starship, it doubled 39
million tokens and the image of 320 MB. The compiler tells of the walk with SUBT=1.
"""
import os
import subprocess
import sys
import tempfile

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../tools"))
import rustversion  # rustc of the version that we follow

compiler = os.path.abspath(sys.argv[1])
WALK = "imports, macros ("

# `count` tells how often it was called in this crate: rustc goes through the source in order.
MACROS = """
extern crate proc_macro;
use proc_macro::TokenStream;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
static CALLS: AtomicU32 = AtomicU32::new(0);
fn next() -> u32 { CALLS.fetch_add(1, Relaxed) + 1 }
#[proc_macro] pub fn answer(_: TokenStream) -> TokenStream { "42u32".parse().unwrap() }
#[proc_macro] pub fn count(_: TokenStream) -> TokenStream { format!("{}u32", next()).parse().unwrap() }
#[proc_macro_derive(Number)] pub fn number(item: TokenStream) -> TokenStream {
    let name = item.into_iter().skip_while(|t| t.to_string() != "struct").nth(1).unwrap();
    format!("impl {name} {{ pub const NUMBER: u32 = {}; }}", next()).parse().unwrap()
}
/// Writes the call of a macro of `serious`, which writes one of a foreign macro.
#[proc_macro] pub fn write_call(_: TokenStream) -> TokenStream { "serious::counted!()".parse().unwrap() }
"""
# The first of these has the more crates below it, so that the image of the program begins with it.
SERIOUS = """
pub use small::one;
pub use macros::{answer, count, write_call, Number};
pub mod inner { pub use macros::*; pub use macros as renamed; }
#[macro_export] macro_rules! hidden { () => { $crate::answer!() } }
#[macro_export] macro_rules! counted { () => { $crate::count!() } }
#[macro_export] macro_rules! derived { ($name:ident) => { #[derive($crate::Number)] pub struct $name; } }
#[macro_export] macro_rules! makes { ($name:ident) => { macro_rules! $name { () => { $crate::inner::renamed::count!() } } } }
pub fn serious() -> u32 { answer!() }
"""
PLAIN = """
macro_rules! item { ($name:ident) => { pub fn $name() -> u32 { 1 } } }
item!(answer);
"""
# What leads to the foreign macros without naming their crate. Each of them is a crate that has only `serious` or `between`.
LED = {
    "led": "pub fn all() -> Vec<u32> { vec![serious::hidden!()] }",
    "reexport": """
        use serious::{count, Number as Renamed};
        pub fn all() -> Vec<u32> { vec![count!(), First::NUMBER, serious::inner::count!(), Second::NUMBER] }
        #[derive(Renamed)] struct First;
        #[derive(serious::inner::Number)] struct Second;
    """,
    "macro_use": """
        #[macro_use] extern crate serious;
        pub fn all() -> Vec<u32> { vec![counted!(), First::NUMBER, counted!()] }
        derived!(First);
    """,
    "rules": """
        serious::derived!(First);
        serious::makes!(late);
        pub fn all() -> Vec<u32> { vec![late!(), First::NUMBER, Second::NUMBER, late!()] }
        serious::derived!(Second);
    """,
    "written": """
        pub fn all() -> Vec<u32> { vec![serious::write_call!(), serious::count!(), serious::write_call!()] }
    """,
    "between": """
        pub use serious::*;
        pub use serious as below;
        #[macro_export] macro_rules! again { ($name:ident) => { $crate::derived!($name); } }
        pub fn all() -> Vec<u32> { vec![] }
    """,
    "far": """
        use between::*;
        between::again!(First);
        pub fn all() -> Vec<u32> { vec![count!(), First::NUMBER, between::below::counted!()] }
    """,
}
ON = {"far": "between"}
MAIN = "\nfn main() { println!(\"{:?}\", all()) }"
PROGRAM = "fn main() { println!(\"{}\", plain::answer() + serious::serious() + serious::one() + led::all()[0]) }"
SUFFIX = "dylib" if sys.platform == "darwin" else "so"


def compile_crate(command, folder, name, text, *options):
    """Compiles `text` and returns how often the walk ran."""
    with open(f"{folder}/{name}.rs", "w") as f:
        f.write(text)
    command = [*command, "-A", "warnings", "--edition", "2021", *options, f"{name}.rs", "-L", "."]
    done = subprocess.run(command, cwd=folder, env={**os.environ, "SUBT": "1"}, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{name}: {done.stderr}")
    return done.stderr.count(WALK)


def library(command, folder, name, text, *used):
    externs = [x for crate in used for x in extern(crate)]
    return compile_crate(command, folder, name, text, "--crate-type", "rlib", "-o", f"lib{name}.rlib", *externs)


def extern(name):
    return ["--extern", f"{name}=lib{name}.{SUFFIX if name == 'macros' else 'rlib'}"]


def run(folder, name):
    return f"{name}: " + subprocess.run([f"{folder}/{name}"], capture_output=True, text=True).stdout


def build_all(command):
    """How often the walk ran for each crate, and what the programs print."""
    with tempfile.TemporaryDirectory() as folder:
        macros = ["--crate-type", "proc-macro", "--extern", "proc_macro", "-o", f"libmacros.{SUFFIX}"]
        compile_crate(command, folder, "macros", MACROS, *macros)
        library(command, folder, "small", "pub fn one() -> u32 { 1 }")
        walks = {"serious": library(command, folder, "serious", SERIOUS, "small", "macros")}
        walks["plain"] = library(command, folder, "plain", PLAIN)
        printed = ""
        for name, text in LED.items():
            below = ON.get(name, "serious")
            walks[name] = library(command, folder, name, text, below)
            # As a program too: if a library is read again for a program, its macros count from 1 again.
            itself = f"{name}_itself"
            walks[itself] = compile_crate(command, folder, itself, text + MAIN, "-o", itself, *extern(below))
            printed += run(folder, itself)
        # Here `plain` is compiled again, on top of `serious` and `led`.
        used = [x for name in ["serious", "plain", "led"] for x in extern(name)]
        walks["program"] = compile_crate(command, folder, "program", PROGRAM, "-o", "program", *used)
        printed += run(folder, "program")
    return walks, printed


def main():
    walks, printed = build_all([compiler])
    # In the program itself and in all others the walk is needed.
    expected = {name: 0 if name == "plain" else 1 for name in walks}
    if walks != expected:
        sys.exit(f"the walk ran {walks}, expected {expected}")
    _, wanted = build_all(["rustc"])
    if printed != wanted:
        sys.exit(f"it prints\n{printed}and with rustc\n{wanted}")
    print("foreign_reach: only crates that can be led to a foreign macro look for them, and those find them in order")


main()
