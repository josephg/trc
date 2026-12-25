#!/usr/bin/env python3
"""tests/many_crates.py COMPILER [ARGS..]: a program that stands on 40 crates which know nothing of one another.

All but one of these libraries are compiled again for it, one on top of the other. That once kept the memory of each until the end: 8 GB for a program with 110 of them.
Some of the images also hold the tables of the ones below them again, so each crate gives the program something of every kind here.
"""
import os
import resource
import subprocess
import sys
import tempfile

CRATES = 40
# Each took some 60 MB that nobody gave back; now it is 1 or 2.
MEMORY_PER_CRATE = 15 << 20

LIBRARY = """
#[derive(Clone, Debug, PartialEq)]
pub struct Thing{i}<T> {{ pub value: T, pub name: &'static str }}
pub enum Kind{i} {{ One(u32), Other {{ n: u64 }} }}
pub trait Doubled{i} {{ const EXTRA: u32 = {i}; fn doubled(&self) -> u32; }}
impl Doubled{i} for u32 {{ fn doubled(&self) -> u32 {{ self * 2 + Self::EXTRA }} }}
impl<T: Doubled{i}> Doubled{i} for Thing{i}<T> {{ fn doubled(&self) -> u32 {{ self.value.doubled() + self.name.len() as u32 }} }}
pub mod inner {{ pub const TABLE: [u32; 3] = [{i}, {i} + 1, {i} + 2]; pub fn largest<T: PartialOrd + Copy>(l: &[T]) -> T {{ let mut m = l[0]; for x in l {{ if *x > m {{ m = *x; }} }} m }} }}
#[macro_export]
macro_rules! thing{i} {{ ($e:expr) => {{ $crate::Thing{i} {{ value: $e, name: "thing{i}" }} }} }}
impl Kind{i} {{ pub fn get(&self) -> u64 {{ match self {{ Kind{i}::One(n) => *n as u64, Kind{i}::Other {{ n }} => *n + {i} }} }} }}
"""
# The program names none of these: only what the derive makes leads to them, and they to the other macros of the crate `made`.
HIDDEN = """
pub use made;
#[macro_export]
macro_rules! hidden_value { () => { $crate::made::answer!() } }
#[macro_export]
macro_rules! hidden_item { () => { $crate::made::function!{} } }
"""
# As `syn` and `quote`: a library that names `proc_macro`, and one that does not. The crate of macros needs both, and what the compiler has for such crates.
TOKENS = """
extern crate proc_macro;
use proc_macro::{TokenStream, TokenTree};
pub fn literals(t: TokenStream) -> impl Iterator<Item = TokenTree> { t.into_iter().filter(|x| matches!(x, TokenTree::Literal(_))) }
"""
NUMBERS = """
pub enum List { Some(Vec<u32>), None }
impl List { pub fn iter(&self) -> std::slice::Iter<'_, u32> { match self { List::Some(l) => l.iter(), List::None => [].iter() } } }
pub fn below(n: u32) -> impl Iterator<Item = u32> + Clone { (0..n).map(|x| x * 2) }
"""
MACROS = """
extern crate proc_macro;
use proc_macro::TokenStream;
trait Parts { fn doubled(&self) -> impl Iterator<Item = u32> + '_; }
impl Parts for numbers::List { fn doubled(&self) -> impl Iterator<Item = u32> + '_ { self.iter().enumerate().map(|(i, n)| *n * 2 + i as u32) } }
fn parts<'a>(l: &'a [u32]) -> impl Iterator<Item = u32> + 'a { let m = numbers::below(7).max(); l.iter().copied().filter(move |x| Some(*x) > m) }
#[proc_macro] pub fn answer(_: TokenStream) -> TokenStream {
    let n: u32 = parts(&[1, 42, 3]).sum::<u32>() + numbers::List::Some(vec![0]).doubled().sum::<u32>();
    tokens::literals(format!("+ {n}u32 -").parse().unwrap()).collect()
}
#[proc_macro] pub fn function(_: TokenStream) -> TokenStream { "pub fn from_function() -> u32 { 7 }".parse().unwrap() }
#[proc_macro_derive(Hidden)] pub fn hidden(_: TokenStream) -> TokenStream {
    "impl Asks { pub fn value() -> u32 { crate0::hidden_value!() } } pub mod late { crate0::hidden_item!{} }".parse().unwrap()
}
"""
USE = """
    {{
        let t = crate{i}::thing{i}!({i}u32);
        assert_eq!(t.clone(), crate{i}::Thing{i} {{ value: {i}, name: "thing{i}" }});
        sum += crate{i}::Doubled{i}::doubled(&t) as u64 + crate{i}::inner::largest(&crate{i}::inner::TABLE) as u64;
        sum += crate{i}::Kind{i}::One({i}).get() + crate{i}::Kind{i}::Other {{ n: 1 }}.get();
    }}"""


def program(crates):
    uses = "".join(USE.format(i=i) for i in range(crates))
    return f"""#[derive(made::Hidden)] pub struct Asks;
fn main() {{
    let mut sum = 0u64;{uses}
    println!("{{sum}} {{}} {{}}", Asks::value(), late::from_function());
}}"""


def expected(crates):
    names = sum(len(f"thing{i}") for i in range(crates))
    # `doubled` is 3 * i and the name, the largest i + 2, the kinds i and i + 1.
    return f"{sum(6 * i + 3 for i in range(crates)) + names} 42 7\n"


def compile_it(folder, compiler, name, text, *options):
    source = os.path.join(folder, name + ".rs")
    with open(source, "w") as file:
        file.write(text)
    command = [*compiler, source, "--crate-name", name, "--edition", "2021", "--out-dir", folder, "-L", folder, *options]
    child = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    said = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    if status != 0:
        sys.exit(f"{name} was not compiled:\n{said[-2000:]}")
    return usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


def libraries(folder, compiler):
    needed = []
    for name, text in (("tokens", TOKENS), ("numbers", NUMBERS)):
        compile_it(folder, compiler, name, text, "--crate-type", "rlib")
        needed += ["--extern", f"{name}={folder}/lib{name}.rlib"]
    compile_it(folder, compiler, "made", MACROS, "--crate-type", "proc-macro", *needed)
    ending = {"darwin": ".dylib", "win32": ".dll"}.get(sys.platform, ".so")
    made = "made=" + os.path.join(folder, "libmade" + ending)
    for i in range(CRATES):
        text = LIBRARY.format(i=i) + (HIDDEN if i == 0 else "")
        compile_it(folder, compiler, f"crate{i}", text, "--crate-type", "rlib", *(["--extern", made] if i == 0 else []))
    return made


def build_and_run(folder, compiler, made, crates):
    """Returns the memory that the compiler took."""
    name = f"program{crates}"
    externs = [x for i in range(crates) for x in ("--extern", f"crate{i}={folder}/libcrate{i}.rlib")]
    memory = compile_it(folder, compiler, name, program(crates), "--crate-type", "bin", "--extern", made, *externs)
    said = subprocess.run([os.path.join(folder, name)], capture_output=True, text=True, timeout=20).stdout
    if said != expected(crates):
        sys.exit(f"FAIL {name}: it said {said!r} and not {expected(crates)!r}")
    return memory


def main():
    compiler = [os.path.abspath(sys.argv[1]), *sys.argv[2:]]
    with tempfile.TemporaryDirectory() as folder:
        os.environ["DERUST_CACHE"] = os.path.join(folder, "cache")
        made = libraries(folder, compiler)
        one, many = (build_and_run(folder, compiler, made, n) for n in (1, CRATES))
    good = many - one < CRATES * MEMORY_PER_CRATE
    print(f"{'ok' if good else 'FAIL'}: a program on 1 crate took {one >> 20} MB to compile, on {CRATES} crates {many >> 20} MB")
    sys.exit(not good)


main()
