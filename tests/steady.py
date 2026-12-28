#!/usr/bin/env python3
"""tests/steady.py COMPILER [-j N] [--times N] : what a compile gives does not depend on which thread came first.

Each case in CASES once did, in a few builds of a hundred, on a busy machine. So each is built many times by the engine, and many builds go on at once.
What depended on which program came first needs no chance: `either_first` builds two programs in both orders.
"""
import argparse
import concurrent.futures
import os
import shutil
import sys
import tempfile

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../tools"))
import samebytes  # noqa: E402

os.environ.setdefault("DERUST_STRICT", "1")  # a crash that is caught is a crash

# Vtables and constants with fns of the library that are there with the checks of `ub_checks()` and without.
SHARED = """
use std::fmt::Debug;
pub static HELD: &(dyn Debug + Sync) = &[Some(5u64), None];
pub const PUSH: fn(&mut Vec<u32>, u32) = Vec::push;
#[derive(Debug)] pub struct Own { pub a: u64, pub b: u8 }
#[inline] pub fn show(x: &dyn Debug) -> String { format!("{x:?}") }
// Not inline, so it has the checks for overflow of its own crate, as has what it calls. That needs `<u64 as Debug>::fmt` by itself and in a vtable.
pub fn plain(x: u64, y: u8) -> String { direct(x) + &direct(y) + &direct(Own { a: x, b: y }) }
pub fn direct<T: Debug>(x: T) -> String { format!("{x:?}") }
#[inline] pub fn all() -> String {
    let (a, b): (Vec<u64>, Option<i8>) = (vec![1, 2], Some(3));
    let mut v = vec![1];
    PUSH(&mut v, 3);
    let l: [&dyn Debug; 7] = [&a, &b, &(1u8, 2u16), &[7i32; 3], &std::cell::Cell::new(4u16), &Own { a: 7, b: 8 }, HELD];
    let evens: Box<dyn Iterator<Item = u32>> = Box::new((0..5u32).step_by(2));
    let each: &mut dyn Iterator<Item = &u32> = &mut v.iter();
    format!("{} {} {:?} {:?}", plain(5, 6), l.iter().map(|x| show(*x)).collect::<String>(), evens.collect::<Vec<_>>(), each.next())
}
"""
# Bodies with errors, which the crates above need: they may be the first to read them.
WRONG = """
pub struct Kept { pub b: u8 }
pub fn first<T: Copy>(x: &Kept, y: T) -> (u8, T) { (x.a, y) }
#[inline] pub fn second(x: &Kept) -> u8 { x.a }
pub fn third<T>(x: Kept, _: T) -> u8 { x.a }
#[inline] pub fn fourth(x: u8) -> Kept { Kept { a: x } }
"""


def plan(folder, libraries, programs):
    """The text for DERUST_WORLD. Both are lists of (name, text, options); each program stands on all libraries, and these on nothing."""
    lines = []
    for i, (name, text, options) in enumerate([*libraries, *programs]):
        file = f"{folder}/{name}.rs"
        with open(file, "w") as f:
            f.write(text)
        words = [file, "--edition", "2021", "--reproducible", *options]
        if i < len(libraries):
            line = ["L", "", f"\x1d{folder}", *words, "--crate-type", "lib", "-o", f"{folder}/lib{name}.rlib"]
        else:
            below = [w for lib, _, _ in libraries for w in ("--extern", f"{lib}={folder}/lib{lib}.rlib")]
            line = ["P", " ".join(map(str, range(len(libraries)))), f"\x1d{folder}", *words, "-o", f"{folder}/{name}", *below]
        lines.append("\x1f".join(line) + "\n")
    return "".join(lines)


def errors_below(side):
    """All errors of a library are told, whoever reads its bodies first."""
    uses = "fn main() { let k = low::fourth(1); println!(\"{:?} {} {}\", low::first(&k, 2), low::second(&k), low::third(k, 3)) }\n"
    samebytes.engine(side, plan(side.folder, [("low", WRONG, [])], [(f"p{i}", uses, []) for i in range(6)]), ["-j8"])
    side.calls = [(name, code, samebytes.in_any_order(said)) for name, code, said in side.calls]


def either_first(compiler, base):
    """What is wrong if two programs, with other checks each, are not the same files whichever is made first. Each has a library with the checks of the other."""
    uses, off, made = "fn main() { println!(\"{} {}\", low::all(), calm::all()) }\n", ["-C", "debug-assertions=off"], []
    for turn in (1, -1):
        folder = f"{base}/either"
        os.mkdir(folder)
        side = samebytes.Side(compiler, folder)
        samebytes.engine(side, plan(folder, [("low", SHARED, []), ("calm", SHARED, off)], [("loud", uses, []), ("quiet", uses, off)][::turn]), ["-j1"])
        for name in ("loud", "quiet"):
            side.take(name, f"{folder}/{name}")
        made.append(side)
        shutil.rmtree(folder)
    if made[0].calls[0][1] != 0 or len(made[0].files) != 2:
        return [f"no programs: {made[0].calls[0][2][:300]}"]
    return list(samebytes.differences(*made))


CASES = [
    # Each crate has its own copy of an impl for an opaque type, and saw that of another: "multiple impls satisfy".
    (samebytes.case_of_crates, ("tests/crates/55_opaque_impls.rs", ["-g"], True)),
    # The help below this error listed the copies, too.
    (samebytes.case_of_crates, ("tests/crates_err/101_opaque_impl_is_not_for_what_is_behind.rs", ["-g"], True)),
    # A body that a crate above was just reading was left to that one, which tells no errors of others.
    (errors_below, ()),
]
if sys.platform == "linux":
    # A static that the assembly of a crate defines was in a program that does not use it, if that crate had been read by then.
    CASES.append((samebytes.one_project, ("tests/run_linux/asm_static.rs", True)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("-j", type=int, default=int(os.environ.get("CORES", 4)))
    parser.add_argument("--times", type=int, default=300)
    args = parser.parse_args()
    compiler = os.path.abspath(args.compiler)
    with tempfile.TemporaryDirectory(prefix="steady") as base, concurrent.futures.ProcessPoolExecutor(args.j) as pool:
        os.environ["DERUST_CACHE"] = f"{base}/std"
        samebytes.make_images(compiler, f"{base}/std", [samebytes.HOST])
        jobs = [(((compiler, compiler), base), "steady", *case) for case in CASES for _ in range(args.times)]
        failed = {}
        orders = either_first(compiler, base)
        for job, (*_, wrong) in zip(jobs, pool.map(samebytes.compare, jobs, chunksize=2)):
            if wrong:
                failed.setdefault(job[3][0] if job[3] else job[2].__name__, []).append(wrong[0])
    for name, wrong in failed.items():
        print(f"FAIL {name}: another result in {len(wrong)} of {args.times}: {wrong[0]}")
    for wrong in orders:
        print(f"FAIL, another program if the other one is first: {wrong}")
    print(f"steady: {len(CASES)} cases, built {2 * args.times} times each, {len(failed)} not always the same")
    return bool(failed or orders)


if __name__ == "__main__":
    sys.exit(main())
