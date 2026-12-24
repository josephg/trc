#!/usr/bin/env python3
"""tests/one_go.py COMPILER [ARGS..]: what a dependency has in its bodies is no reason to compile a program a second time.

The compiler begins again when a body needs something that has to be known from the start, such as the level of a lint
in an attribute there. That makes a program take twice as long, and nothing else shows it: so this counts the goes,
by the lines that SUBT=1 in the environment prints for each."""
import os
import subprocess
import sys
import tempfile

LIBRARY = """
pub fn f(x: u32) -> u32 { #[warn(unused_variables)] let y = 1; #[deny(unused_mut)] let mut z = x; z += 1; z }
pub fn g<T: Copy>(x: T) -> T { #[forbid(unused_must_use)] { x } }
"""
PROGRAM = "fn main() { println!(\"{}\", a::f(1) + a::g(2)); }"
# Here the attribute counts: the second go is what is wanted, and shows that the lines are still there to be counted.
ASKS = "fn main() { #[warn(unused_variables)] let y = 1; println!(\"{}\", a::f(1)); }"


def compile_in(folder, compiler, name, text, *more):
    """Compiles `text` and returns how often the bodies were compiled."""
    source = os.path.join(folder, name + ".rs")
    with open(source, "w") as file:
        file.write(text)
    command = [*compiler, "--edition", "2021", source, *more]
    result = subprocess.run(command, cwd=folder, env={**os.environ, "SUBT": "1"}, capture_output=True, text=True, timeout=60)
    if result.returncode != 0:
        sys.exit(f"{name}.rs: {result.stderr[-1000:]}")
    return sum(line.split()[:1] == ["batches"] for line in result.stderr.splitlines())


def main():
    compiler = [os.path.abspath(sys.argv[1]), *sys.argv[2:]]
    with tempfile.TemporaryDirectory() as folder:
        compile_in(folder, compiler, "a", LIBRARY, "--crate-name", "a", "--crate-type", "lib", "-o", "liba.rlib")
        use = ["--extern", "a=liba.rlib", "-o", "program"]
        compile_in(folder, compiler, "warm", PROGRAM, *use)  # this one may make images, too
        goes = compile_in(folder, compiler, "program", PROGRAM, *use)
        asked = compile_in(folder, compiler, "asks", ASKS, *use)
    print(f"a lint in a dependency: {goes} go, one in the program: {asked}")
    if (goes, asked) != (1, 2):
        sys.exit("FAIL: 1 and 2 are expected")


main()
