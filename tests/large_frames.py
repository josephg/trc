#!/usr/bin/env python3
"""tests/large_frames.py COMPILER [ARGS..]: a stack that is used up by large frames ends the program at the page that guards its end.

Such a frame could jump over that page into other memory, so each fn that makes one touches every page on the way down.
rustc's std says "has overflowed its stack" for an access to that page only; one that goes past it is another fault.
REMOTE=HOST: the programs run there by ssh, with a stack of 8 MB, one at a time (give `--target` too). The one file there is removed at the end."""
import os
import subprocess
import sys
import tempfile

PROGRAM = """
use std::hint::black_box;
#[inline(never)]
fn deep<const N: usize>(n: u32) -> u8 {
    let mut a = [0u8; N];
    black_box(&mut a)[0] = n as u8;
    // The other end is used first, to see that it is not what is touched by chance.
    if n == 0 { a[N - 1] } else { deep::<N>(n - 1).wrapping_add(a[N / 2]) }
}
/// Nothing but the frame itself: no byte of it is written.
#[inline(never)]
fn once<const N: usize>() -> usize {
    let a = std::mem::MaybeUninit::<[u8; N]>::uninit();
    black_box(a.as_ptr()) as usize & 1
}
#[repr(align(65536))]
struct Wide([u8; 65536]);
#[inline(never)]
fn wide(n: u32) -> u8 {
    let mut a = Wide([0; 65536]);
    black_box(&mut a).0[0] = n as u8;
    assert_eq!(&raw const a as usize % 65536, 0);
    if n == 0 { a.0[1] } else { wide(n - 1).wrapping_add(a.0[2]) }
}
type Many = [u64; 9000];
/// By value, from one to the next.
#[inline(never)]
fn passed(a: Many, n: u64) -> u64 { let mut b = a; b[1] += n; if n == 0 { b[0] } else { passed(black_box(b), n - 1) + a[1] } }
fn work(what: &str, n: u32) -> u64 {
    match what {
        "page" => deep::<4097>(n) as u64,
        "pages" => deep::<20000>(n) as u64,
        "large" => deep::<1000000>(n) as u64,
        "once" => once::<30000000>() as u64,
        "wide" => wide(n) as u64,
        _ => passed([1; 9000], n as u64),
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (what, n) = (a[1].clone(), a[3].parse().unwrap());
    if a[2] == "main" { println!("{}", work(&what, n)); return; }
    let size = if a[2] == "small" { 256 << 10 } else { 4 << 20 };
    std::thread::Builder::new().name("deep".into()).stack_size(size).spawn(move || println!("{}", work(&what, n))).unwrap().join().unwrap();
}
"""

# With `-O` none of these needs room on the stack, which is smaller than one of them.
SAVED = """
const LEN: usize = 1 << 20;
const C: [u8; LEN] = { let mut a = [3; LEN]; a[LEN - 1] = 4; a };
fn vec_of() -> usize { let v = vec![unsafe { std::mem::zeroed::<[u8; LEN]>() }]; v.len() }
fn unused() -> usize { let _a: [u8; LEN] = unsafe { std::mem::zeroed() }; 1 }
fn boxed() -> usize { let v = Box::new([1u8; LEN]); v.len() + v[LEN - 1] as usize }
fn pushed() -> usize { let mut v = Vec::with_capacity(2); v.push([1u8; LEN]); v.push([2; LEN]); (v[0][5] + v[1][LEN - 1]) as usize }
fn zeroed() -> usize { let v: Box<[u8; LEN]> = Box::new(unsafe { std::mem::zeroed() }); v[7] as usize }
fn constant() -> usize { let v = Box::new(C); (v[0] + v[LEN - 1]) as usize }
fn main() {
    for (f, want) in [(vec_of as fn() -> usize, 1), (unused, 1), (boxed, LEN + 1), (pushed, 3), (zeroed, 0), (constant, 7)] {
        assert_eq!(std::thread::Builder::new().stack_size(LEN / 2).spawn(f).unwrap().join().unwrap(), want);
    }
}
"""

# Three values that fit, which together don't: 4.29 GB is 104 bytes more than a number of 32 bits can say. Places in a frame are numbers of 32 bits with a sign. As with rustc such a fn compiles, and
# overflows its stack when it is called, whichever that is. One that is not called does no harm.
TOO_LARGE = """
use std::{hint::black_box, mem::MaybeUninit};
#[inline(never)]
fn three() {
    let a = MaybeUninit::<[u8; %d]>::uninit();
    let b = MaybeUninit::<[u8; %d]>::uninit();
    let c = MaybeUninit::<[u8; %d]>::uninit();
    black_box((a.as_ptr(), b.as_ptr(), c.as_ptr()));
}
fn main() {
    if std::env::args().count() > 1 { three(); }
}
"""

REMOTE = os.environ.get("REMOTE")
FREEBSD = any("freebsd" in arg for arg in sys.argv)
THERE = "derust-large-frames"


def remote(command, **more):
    return subprocess.run(["ssh", "-o", "BatchMode=yes", REMOTE, command], timeout=60, **more)


def run(path, *args):
    if REMOTE:
        done = remote(f"ulimit -c 0; ulimit -s 8192; ulimit -t 10; nice -n 20 ./{THERE} {' '.join(args)}; exit $?", capture_output=True, text=True)
        # The shell there says 128 and the number of the signal.
        code = done.returncode
        return 128 - code if code > 128 else code, done.stderr
    done = subprocess.run([path, *args], capture_output=True, text=True, timeout=60)
    return done.returncode, done.stderr


def send(path):
    if REMOTE:
        with open(path, "rb") as f:
            remote(f"cat > {THERE} && chmod 700 {THERE}", stdin=f, check=True)


def check(path, what, thread):
    """What is wrong with `what` in that thread, or None."""
    code, err = run(path, what, thread, "1000000")
    name = "main" if thread == "main" else "deep"
    said = any(line.startswith(f"thread '{name}'") and line.endswith("has overflowed its stack") for line in err.split("\n"))
    # std has no such message on FreeBSD, also with rustc: there it is the plain signal.
    good = code == -11 if FREEBSD else code == -6 and said
    if not good:
        return f"{what} in {thread}: code {code}, {err.strip()[-200:]!r}"
    return None


def main():
    compiler, args = sys.argv[1], sys.argv[2:]
    bad = []
    with tempfile.TemporaryDirectory() as d:
        source, program = os.path.join(d, "p.rs"), os.path.join(d, "p")
        with open(source, "w") as f:
            f.write(PROGRAM)
        for level in ["-Copt-level=0", "-Copt-level=3"]:
            subprocess.run([compiler, source, "-o", program, *args, level], check=True)
            send(program)
            for what in ["page", "pages", "large", "wide", "passed"]:
                bad += [check(program, what, thread) for thread in ["main", "spawned", "small"]]
                if what != "large" and run(program, what, "spawned", "3")[0] != 0:
                    bad.append(f"{what}: does not run with enough stack")
            bad += [check(program, "once", thread) for thread in ["main", "spawned", "small"]]
        with open(source, "w") as f:
            f.write(SAVED)
        subprocess.run([compiler, source, "-o", program, *args, "-O"], check=True)
        send(program)
        code, err = run(program)
        if code != 0:
            bad.append(f"-O: large values that only go to the heap: code {code}, {err.strip()[-200:]!r}")
        for size in [500_000_000, 1_000_000_000, 1_431_655_800]:
            with open(source, "w") as f:
                f.write(TOO_LARGE % (size, size, size))
            for level in ["-Copt-level=0", "-Copt-level=3"]:
                subprocess.run([compiler, source, "-o", program, *args, level], check=True)
                send(program)
                if run(program)[0] != 0:
                    bad.append(f"a frame of 3 * {size} bytes that nobody needs does harm")
                bad.append(check(program, f"3 * {size}", "main"))
    if REMOTE:
        remote(f"rm -f {THERE}", check=True)
    bad = [x for x in bad if x]
    for x in bad:
        print("FAIL", x)
    print("large frames:", "ok" if not bad else f"{len(bad)} wrong")
    sys.exit(bool(bad))


main()
