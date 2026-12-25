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
BODY = "println!(\"{}\", a::f(1) + a::g(2));"
# Name, text, more options, how many goes.
PROGRAMS = [
    ("a lint in a dependency", f"fn main() {{ {BODY} }}", [], 1),
    ("a lint that is not looked for", f"#![deny(clippy::all)] fn main() {{ {BODY} }}", [], 1),
    ("lints that are capped", f"#![deny(unused_variables)] fn main() {{ let y = 1; {BODY} }}", ["--cap-lints", "allow"], 1),
    ("capped, in a body", f"fn main() {{ #[deny(unused_variables)] let y = 1; {BODY} }}", ["--cap-lints", "allow"], 1),
    # Here the attribute counts: the second go is what is wanted, and shows that the lines are still there to be counted.
    ("a lint in a body", f"fn main() {{ #[warn(unused_variables)] let y = 1; {BODY} }}", [], 2),
]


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
    bad = 0
    with tempfile.TemporaryDirectory() as folder:
        compile_in(folder, compiler, "a", LIBRARY, "--crate-name", "a", "--crate-type", "lib", "-o", "liba.rlib")
        use = ["--extern", "a=liba.rlib", "-o", "program"]
        compile_in(folder, compiler, "warm", PROGRAMS[0][1], *use)  # this one may make images, too
        for name, text, more, wanted in PROGRAMS:
            goes = compile_in(folder, compiler, "program", text, *use, *more)
            bad += goes != wanted
            print(f"{'ok' if goes == wanted else 'FAIL'}: {name}: {goes} of {wanted}")
    sys.exit(bad != 0)


main()
