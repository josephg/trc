#!/usr/bin/env python3
"""tests/growth_of_drops.py COMPILER : do the instructions that the compiler needs for a fn grow in line with it, whatever it does with its
variables that have to be dropped? With 500 and 2,000 of them: four times as many would be right. MOST has what each case needs today, which may
only fall. x86-64 Linux with `perf`."""
import os, platform, re, shutil, subprocess, sys, tempfile

MOST = {
    "moved, the first one first": 6.5,
    "moved, the last one first": 7.1,
    "moved in one branch": 11.4,
    "ways out": 52,
    "loops 5 deep": 13,
    "loops 20 deep": 13,
}


def variables(n, each, backwards=False, end=""):
    made = "".join(f"let mut a{i} = make(1);\n" for i in range(n))
    return f"{{ {made}{''.join(each(i) for i in (reversed(range(n)) if backwards else range(n)))}{end} }}"


def loops(n, deep):
    """Loops within each other, each of which moves a variable that it has again only at the end of the one within it."""
    def nest(i):
        opens = "".join(f"let mut a{i}_{k} = make(1); loop {{ if one() == 2 {{ break }} eat(a{i}_{k});\n" for k in range(deep))
        closes = "".join((f"a{i}_{k - 1} = make(2); " if k else "") + "step(); break }\n" for k in reversed(range(deep)))
        return opens + closes
    return "{ " + "".join(nest(i) for i in range(n)) + " }"


def guards(n):
    ways = " | ".join(f"({i}, _) | (_, {i})" for i in range(50))
    return "{ " + f"match (one(), 2) {{ {ways} if one() == 2 => step(), _ => step() }}\n" * (n // 100) + " }"


CASES = {
    "moved, the first one first": lambda n: variables(n, lambda i: f"eat(a{i});\n", end="step();"),
    "moved, the last one first": lambda n: variables(n, lambda i: f"eat(a{i});\n", True, "step();"),
    "moved in one branch": lambda n: variables(n, lambda i: f"if one() == 2 {{ eat(a{i}) }}\n"),
    "assigned": lambda n: variables(n, lambda i: f"a{i} = make(2);\n"),
    "ways out": lambda n: variables(n, lambda i: f"if one() == 2 {{ eat(a{i}); return }}\n"),
    "alternatives with a guard": guards,
    "loops 5 deep": lambda n: loops(n // 5, 5),
    "loops 20 deep": lambda n: loops(n // 20, 20),
}
HEAD = """pub struct R(i32);
impl Drop for R { fn drop(&mut self) { step() } }
#[inline(never)] pub fn step() {}
#[inline(never)] pub fn one() -> i32 { 1 }
#[inline(never)] pub fn make(n: i32) -> R { R(n) }
#[inline(never)] pub fn eat(_: R) {}
"""


def count(compiler, text, folder):
    with open(f"{folder}/x.rs", "w") as f:
        f.write(HEAD + "pub fn f() " + text)
    words = [compiler, f"{folder}/x.rs", "--crate-type", "lib", "--edition", "2021", "-j", "1", "-o", f"{folder}/x.rlib"]
    done = subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u", *words], capture_output=True, text=True, errors="replace", env={**os.environ, "DERUST_STRICT": "1"})
    if done.returncode:
        return None, done.stderr[-300:]
    return int(re.search(r"^(\d+),\w*,instructions", done.stderr, re.M)[1]), ""


def main():
    if platform.system() != "Linux" or platform.machine() != "x86_64" or not shutil.which("perf"):
        print("NOT RUN: it needs x86-64 Linux with perf")
        return 0
    bad = 0
    with tempfile.TemporaryDirectory() as folder:
        count(sys.argv[1], "{}", folder)  # The first call may have to make the library.
        nothing, said = count(sys.argv[1], "{}", folder)
        if nothing is None:
            sys.exit(said)
        for name, text in CASES.items():
            (small, _), (large, said) = (count(sys.argv[1], text(n), folder) for n in (500, 2_000))
            if small is None or large is None:
                print(f"FAILED {name}: does not compile: {said}")
                bad += 1
                continue
            times = (large - nothing) / (small - nothing)
            print(f"{'FAILED ' if times > MOST.get(name, 5) else ''}{name}: {small / 1e6:.0f} and {large / 1e6:.0f} M instructions, {times:.1f} times as many")
            bad += times > MOST.get(name, 5)
    return bad > 0


sys.exit(main())
