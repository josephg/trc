#!/usr/bin/env python3
"""large_counts.py DERUST: programs with more than 65,535 of something, which an instruction or a term has 16 bits for. What rustc takes runs right; what we
refuse has the name of that limit, and nothing is cut off in silence. The programs are written here, as they are long."""
import os
import subprocess
import sys
import tempfile

MANY = 65_540

VARIANTS = "#![recursion_limit = \"256\"]\n#![allow(dead_code)]\nenum E { " + ", ".join(f"V{i}(u32)" for i in range(MANY)) + """ }
struct Far { before: [u8; 70_000], e: E }
fn which(e: &E) -> u32 {
    match e {
        E::V3(x) => 3_000 + x,
        E::V65539(x) => 65_539_000 + x,
        E::V65535(x) => 65_535_000 + x,
        _ => 0,
    }
}
const LAST: E = E::V65539(7);
fn main() {
    let y = std::env::args().count() as u32;
    let far = Far { before: [1; 70_000], e: E::V65536(y) };
    println!("{} {} {} {}", which(&E::V3(y)), which(&E::V65539(y)), which(&E::V65535(y)), which(&LAST));
    println!("{} {}", matches!(far.e, E::V65536(1)), far.before[69_999]);
}
"""
ALTERNATIVES = "fn is_even(x: u32) -> bool { matches!(x, " + " | ".join(str(2 * i) for i in range(MANY)) + """) }
fn main() {
    println!("{} {} {} {}", is_even(4), is_even(5), is_even(131_078), is_even(131_080));
}
"""
# Loops within loops: more than 255, so many as an instruction could count.
LOOPS = "fn main() { let mut n = 0u64; let all: Vec<u64> = (0..3).collect(); let last = std::hint::black_box(5u64);\n" + "for _ in 0..1 {\n" * 300 + """let own = last + n;
for x in &all { n += x * own; }
n += own;
""" + "}\n" * 300 + "println!(\"{n}\"); }\n"
ARGUMENTS = "fn f(" + ", ".join("_: u8" for _ in range(MANY)) + ") {}\nfn main() { f(" + ", ".join("0" for _ in range(MANY)) + "); }\n"
TUPLE = "type T = (" + "u8, " * MANY + ");\nfn main() { println!(\"{}\", std::mem::size_of::<T>()); }\n"
LIFETIMES = "type F = for<" + ", ".join(f"'a{i}" for i in range(MANY)) + "> fn(&'a65539 u8);\nfn main() { let _: Option<F> = None; }\n"

# Name, program, what it prints or what is wrong with it.
PROGRAMS = [
    ("variants", VARIANTS, "3001 65539001 65535001 65539007\ntrue 1\n", None),
    ("alternatives", ALTERNATIVES, "true false true false\n", None),
    ("loops", LOOPS, "20\n", None),
    ("arguments", ARGUMENTS, None, "function can not have more than 65535 arguments"),
    ("tuple", TUPLE, None, "types side by side"),
    ("lifetimes", LIFETIMES, None, "TooManyLifetimes"),
]


def judge(compiler, folder, name, text, printed, wrong):
    """What is not as it should be, or None."""
    source, program = f"{folder}/{name}.rs", f"{folder}/{name}"
    with open(source, "w") as f:
        f.write(text)
    done = subprocess.run([compiler, "--edition", "2021", "-Awarnings", "-o", program, source], capture_output=True, text=True, errors="replace", timeout=300)
    if wrong:
        said = wrong.lower().replace(" ", "") in done.stderr.lower().replace(" ", "")
        return None if done.returncode == 1 and said else f"exit {done.returncode}, not refused as {wrong}: {done.stderr[-300:]}"
    if done.returncode:
        return f"exit {done.returncode}: {done.stderr[-300:]}"
    ran = subprocess.run([program], capture_output=True, text=True, timeout=60)
    return None if (ran.returncode, ran.stdout) == (0, printed) else f"exit {ran.returncode}, printed {ran.stdout!r}, not {printed!r}"


def main():
    compiler = os.path.abspath(sys.argv[1])
    bad = 0
    with tempfile.TemporaryDirectory() as folder:
        for name, text, printed, wrong in PROGRAMS:
            fault = judge(compiler, folder, name, text, printed, wrong)
            bad += fault is not None
            print(f"{name}: {fault or 'ok'}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
