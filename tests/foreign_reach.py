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

compiler = os.path.abspath(sys.argv[1])
WALK = "imports, macros ("

MACROS = """
extern crate proc_macro;
#[proc_macro] pub fn answer(_: proc_macro::TokenStream) -> proc_macro::TokenStream { "42u32".parse().unwrap() }
"""
# The first of these has the more crates below it, so that the image of the program begins with it.
SERIOUS = """
pub use small::one;
pub use macros::answer;
#[macro_export] macro_rules! hidden { () => { $crate::answer!() } }
pub fn serious() -> u32 { answer!() }
"""
PLAIN = """
macro_rules! item { ($name:ident) => { pub fn $name() -> u32 { 1 } } }
item!(answer);
"""
# Is led to the foreign macro by one of `serious`, and does not name its crate.
LED = "pub fn led() -> u32 { serious::hidden!() }"
PROGRAM = "fn main() { println!(\"{}\", plain::answer() + serious::serious() + serious::one() + led::led()) }"


def compile_crate(folder, name, text, *options):
    """Compiles `text` and returns how often the walk ran."""
    with open(f"{folder}/{name}.rs", "w") as f:
        f.write(text)
    command = [compiler, "--edition", "2021", *options, f"{name}.rs", "-L", "."]
    done = subprocess.run(command, cwd=folder, env={**os.environ, "SUBT": "1"}, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{name}: {done.stderr}")
    return done.stderr.count(WALK)


def library(folder, name, text, *externs):
    return compile_crate(folder, name, text, "--crate-type", "rlib", "-o", f"lib{name}.rlib", *externs)


def main():
    suffix = "dylib" if sys.platform == "darwin" else "so"
    uses_macros = ["--extern", f"macros=libmacros.{suffix}"]
    uses_serious = ["--extern", "serious=libserious.rlib"]
    with tempfile.TemporaryDirectory() as folder:
        compile_crate(folder, "macros", MACROS, "--crate-type", "proc-macro", "-o", f"libmacros.{suffix}")
        library(folder, "small", "pub fn one() -> u32 { 1 }")
        walks = {
            "serious": library(folder, "serious", SERIOUS, "--extern", "small=libsmall.rlib", *uses_macros),
            "plain": library(folder, "plain", PLAIN),
            "led": library(folder, "led", LED, *uses_serious),
        }
        # The program itself has one; `led` stands on `serious` and lies in its image already.
        program = [*uses_serious, "--extern", "plain=libplain.rlib", "--extern", "led=libled.rlib", "-o", "program"]
        walks["program"] = compile_crate(folder, "program", PROGRAM, *program)
        printed = subprocess.run([f"{folder}/program"], capture_output=True, text=True).stdout
    expected = {"serious": 1, "plain": 0, "led": 1, "program": 1}
    if walks != expected or printed != "86\n":
        sys.exit(f"walks {walks}, expected {expected}; it prints {printed!r}, expected 86")
    print("foreign_reach: only crates that can be led to a foreign macro look for them")


main()
