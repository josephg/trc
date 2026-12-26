#!/usr/bin/env python3
"""uncalled.py COMPILER [--rustc] : fns that nobody calls get no code, and what is wrong in them is still an error, just when it is one for rustc.
With --rustc the verdicts that stand here are compared with those of rustc itself."""
import os
import pathlib
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "tools"))
import rustversion

COMPILER = os.path.abspath(sys.argv[1])
bad = []

# A program each, and what is said of it, or None if it is right. rustc evaluates the constants in each fn without parameters, called or not, but not those of the generic fns that it calls.
VERDICTS = {
    "a type": ("fn no() -> u32 { \"x\" } fn main() {}", "mismatched types"),
    "a borrow": ("fn no(s: String) -> String { drop(s); s } fn main() {}", "use of moved value"),
    "a constant of a type, uncalled": ("struct A<const N: usize>; impl<const N: usize> A<N> { const C: usize = 1 / N; } fn no() -> usize { A::<0>::C } fn main() {}", "error"),
    "a constant of a type, called": ("struct A<const N: usize>; impl<const N: usize> A<N> { const C: usize = 1 / N; } fn no() -> usize { A::<0>::C } fn main() { no(); }", "error"),
    "the same two fns away": ("struct A<const N: usize>; impl<const N: usize> A<N> { const C: usize = 1 / N; } fn no() -> usize { A::<0>::C } fn also() { no(); } fn main() { if std::env::args().count() > 9 { also(); } }", "error"),
    "a constant of the program": ("const C: usize = 1 / (3 - 3); fn no() -> usize { C } fn main() {}", "error"),
    "an inline constant, uncalled": ("fn no() { const { panic!(\"here\") } } fn main() {}", "error"),
    "an inline constant, called": ("fn no() { const { panic!(\"here\") } } fn main() { no() }", "error"),
    "a generic fn, uncalled": ("fn g<T>() { const { assert!(size_of::<T>() == 1) } } fn no() { g::<u32>() } fn main() { g::<u8>() }", None),
    "a generic fn, called": ("fn g<T>() { const { assert!(size_of::<T>() == 1) } } fn no() { g::<u32>() } fn main() { no() }", "error"),
    "arithmetic": ("fn no() -> u8 { 255u8 + 1 } fn main() {}", "this arithmetic operation will overflow"),
    "an index": ("fn no() -> u8 { let l = [1u8, 2]; l[7] } fn main() {}", "this operation will panic at runtime"),
    "a method, uncalled": ("struct S; impl S { fn no(&self) { const { panic!() } } } fn main() { let _ = S; }", "error"),
    "a method, called": ("struct S; impl S { fn no(&self) { const { panic!() } } } fn main() { S.no() }", "error"),
    "a method of a trait": ("trait T { fn no(&self); } struct S; impl T for S { fn no(&self) { const { panic!() } } } fn main() { let _ = S; }", "error"),
    "a pointer to it": ("fn no() { const { panic!() } } static F: fn() = no; fn main() { F() }", "error"),
    "a drop": ("struct S; impl Drop for S { fn drop(&mut self) { const { panic!() } } } fn main() { let _s = S; }", "error"),
}
MARK = "a text that only one fn has"
# What a program has to print, and whether the text is in it.
PROGRAMS = {
    "nobody calls it": ('fn no() { println!("MARK"); } fn main() { println!("1"); }', [], False),
    "a chain of them": ('fn no() { println!("MARK"); } fn also(n: u8) { if n > 0 { no(); also(n - 1) } } fn main() { println!("1"); }', [], False),
    "a method": ('struct S; impl S { fn no() { println!("MARK"); } } fn main() { let _ = S; println!("1"); }', [], False),
    "with an opaque type": ('async fn no() -> u8 { println!("MARK"); 1 } fn also() -> impl Sized { println!("MARK"); 1 } fn main() { println!("1"); }', [], False),
    "by a pointer": ('fn no() { println!("MARK"); } static F: [fn(); 1] = [no]; fn main() { F[0]() }', [], True),
    "by a pointer in a constant, by one that nobody calls": ('trait Op { fn op(&self); } impl<F: Fn()> Op for F { fn op(&self) { self() } } fn no() { println!("MARK"); } fn also() { (no as fn()).op() } fn main() { println!("1"); }', [], False),
    "by a macro": ('macro_rules! m { () => { no() } } fn no() { println!("MARK"); } fn main() { m!() }', [], True),
    "by a macro of another crate": ('far::call_it!(); fn deep() { println!("MARK"); } fn no() { deep() } fn main() { far::calls!() }', ["far"], True),
    "from outside": ('#[unsafe(no_mangle)] extern "C" fn no() { println!("MARK"); } fn main() { println!("1"); }', [], True),
    "a name twice": ('mod a { pub fn no() { println!("MARK"); } } mod b { pub fn no() { super::a::no() } } fn main() { b::no() }', [], True),
}
# `calls` names a fn of the program that stands nowhere in it.
MACROS = """extern crate proc_macro; use proc_macro::{TokenStream, TokenTree};
#[proc_macro_attribute] pub fn main(_: TokenStream, item: TokenStream) -> TokenStream { with_body(item) }
fn with_body(item: TokenStream) -> TokenStream {
    let body = item.into_iter().last().unwrap();
    let mut out: TokenStream = "fn main()".parse().unwrap();
    out.extend([TokenTree::Group(proc_macro::Group::new(proc_macro::Delimiter::Brace, TokenStream::from(body)))]);
    out
}
"""
FAR = "#[macro_export] macro_rules! call_it { () => { fn hidden() { no() } } }\n#[macro_export] macro_rules! calls { () => { no() } }\n"
TEST = 'fn helper() { println!("MARK"); }\nfn main() { helper(); }\nfn used() -> u8 { 1 }\n#[test] fn t() { assert_eq!(used(), 1); }\n'


def check(what, got, wanted):
    if got != wanted:
        bad.append(what)
        print(f"BAD uncalled, {what}: {got!r}, not {wanted!r}")


def compile(source, *options, compiler=COMPILER):
    pathlib.Path("p.rs").write_text(source)
    return subprocess.run([compiler, "--edition", "2024", "-A", "dead_code", "-A", "unused", "p.rs", "-o", "p", *options], capture_output=True, text=True, timeout=60)


def verdicts(compiler):
    for what, (source, said) in VERDICTS.items():
        done = compile(source, compiler=compiler)
        check(f"{what} ({os.path.basename(compiler)})", (done.returncode == 0, said is None or said in done.stderr), (said is None, True))


def programs():
    """`far` is the one crate whose macros name a fn that is known too late: all others must be found by their names."""
    pathlib.Path("far.rs").write_text(FAR)
    subprocess.run([COMPILER, "--crate-type", "lib", "far.rs", "-o", "libfar.rlib"], check=True)
    for what, (source, crates, there) in PROGRAMS.items():
        for options in [[], ["-g"], ["-O"]]:
            done = compile(source.replace("MARK", MARK), *options, *(x for c in crates for x in ["--extern", f"{c}=lib{c}.rlib"]))
            if done.returncode:
                check(f"{what} {options}", done.stderr, "a program")
                continue
            if not options:
                late = subprocess.run([COMPILER, "--edition", "2024", "p.rs", "-o", "p", "--time", *(x for c in crates for x in ["--extern", f"{c}=lib{c}.rlib"])], capture_output=True, text=True, env=dict(os.environ, SUBT="1")).stderr.count("made late")
                check(f"{what}, found too late", late > 0, bool(crates))
            said = subprocess.run(["./p"], capture_output=True, text=True, timeout=10).stdout
            check(f"{what} {options}", (said, MARK.encode() in pathlib.Path("p").read_bytes()), (MARK + "\n" if there and what != "from outside" else "1\n", there))
    done = compile(TEST.replace("MARK", MARK), "--test")
    check("main of a crate that is tested", (done.returncode, MARK.encode() in pathlib.Path("p").read_bytes()), (0, False))
    pathlib.Path("macros.rs").write_text(MACROS)
    library = "libmacros.dylib" if sys.platform == "darwin" else "libmacros.so"
    made = subprocess.run([COMPILER, "--edition", "2021", "--crate-type", "proc-macro", "macros.rs", "-o", library, "--time"], capture_output=True, text=True, check=True, env=dict(os.environ, SUBT="1"))
    check("the macros of a crate of macros, found too late", made.stderr.count("made late"), 0)
    options = ["--extern", f"macros={library}"]
    source = TEST.replace("MARK", MARK).replace("fn main", "#[macros::main] fn main")
    for more, there in [(["--test"], False), ([], True)]:
        done = compile(source, *options, *more)
        check(f"main that a macro makes {more}", (done.stderr, MARK.encode() in pathlib.Path("p").read_bytes()), ("", there))
    done = compile(TEST.replace("MARK", MARK), "--test")
    check("its tests", "test result: ok. 1 passed" in subprocess.run(["./p"], capture_output=True, text=True, timeout=10).stdout, True)


def wasm():
    """Another linker, with its own table of fns. The programs are not run."""
    for what, (source, crates, there) in PROGRAMS.items():
        if not crates:
            done = compile(source.replace("MARK", MARK), "--target", "wasm32-wasip1")
            check(f"{what}, wasm", (done.returncode, done.stderr), (0, ""))
            check(f"{what}, its text in wasm", MARK.encode() in pathlib.Path("p").read_bytes(), there)


def main():
    with tempfile.TemporaryDirectory(prefix="uncalled-") as folder:
        os.chdir(folder)
        if "--rustc" in sys.argv:
            rustversion.ask_by_number()
            verdicts("rustc")
        verdicts(COMPILER)
        programs()
        wasm()
        os.chdir("/")
    if bad:
        sys.exit(1)
    print("uncalled: ok")


main()
