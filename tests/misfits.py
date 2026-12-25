#!/usr/bin/env python3
"""misfits.py COMPILER [--rustc]: fragments of macros where rustc takes none of their kind, one program for each.

They are no files in tests/reject*, since the first error of an item ends the compilation. Each must be rejected at the
line where the macro writes the fragment. With --rustc the same is asked of rustc."""
import os
import re
import subprocess
import sys
import tempfile
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../tools'))
import rustversion  # rustc of the version that we follow

# Kind of the fragment | what the macro writes | what it is given
PROGRAMS = """ty|struct $x;|A
ty|enum $x { B }|A
ty|fn $x() {}|a
path|trait $x {}|A
expr|mod $x {}|a
ty|type $x = u8;|A
expr|const $x: u8 = 1;|A
expr|static $x: u8 = 1;|A
ty|struct S { $x: u8 }|a
ty|struct S { pub $x: u8 }|a
path|enum S { $x }|A
expr|enum S { $x, B }|A
ty|struct S<$x>(u8);|A
ty|let $x = 1;|a
ty|struct S { a: u8 } let x = S { $x: 1 };|a
ty|trait T { type $x; }|A
path|type X = self::$x;|A
expr|<u8>::$x;|MAX
ty|use std::vec as $x;|c
ty|$x();|a
ty|$x { a: 1 };|A
ty|1; $x;|A
ty|let x = $x;|A
ty|return $x;|A
expr|let x: $x = 1;|u8
expr|type X = $x;|u8
expr|fn f(x: $x) {}|u8
expr|fn f() -> $x { 1 }|u8
expr|struct S($x);|u8
expr|impl $x {}|A
expr|trait T {} impl T for $x {}|A
pat|let x = $x;|A
pat|type X = $x;|A
pat|1 + $x;|1
ty|match 1 { $x => {} }|a
path|let $x = 1;|new_name
expr|let $x = 1;|new_name
path|match 1 { $x => {} }|new_name"""
LINE = 5


def program(kind, written, given):
    return (f"#![allow(warnings)]\nstruct A;\nfn main() {{\n    macro_rules! m {{ ($x:{kind}) => {{\n        {written}\n    }} }}\n"
            f"    m!({given});\n}}\n")


def command(compiler, folder):
    if compiler == "rustc":
        return ["rustc", "--edition", "2021", "--emit=metadata", "--out-dir", folder]
    return [compiler, "--edition", "2021", "-o", os.path.join(folder, "out")]


def lines_of_errors(output):
    """The lines that the errors are at, not those of warnings."""
    return [int(n) for n in re.findall(r"^error.*\n +--> .*?:(\d+):", output, re.M)]


def main():
    compiler = "rustc" if "--rustc" in sys.argv else sys.argv[1]
    failed = 0
    programs = PROGRAMS.split("\n")
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "misfit.rs")
        for row in programs:
            kind, rest = row.split("|", 1)
            written, given = rest.rsplit("|", 1)
            with open(path, "w") as out:
                out.write(program(kind, written, given))
            done = subprocess.run(command(compiler, folder) + [path], capture_output=True, text=True, timeout=60)
            lines = lines_of_errors(done.stderr)
            # The name that a pattern cannot make is told where it is given.
            wanted = {LINE, LINE + 2} if given == "new_name" else {LINE}
            if done.returncode != 1 or not wanted & set(lines):
                failed += 1
                print(f"FAIL {row}: exit {done.returncode}, errors at {lines}")
    print(f"misfits: {len(programs) - failed} of {len(programs)}")
    sys.exit(failed != 0)


if __name__ == "__main__":
    main()
