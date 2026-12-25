#!/usr/bin/env python3
"""tests/slow_constants.py COMPILER [ARGS..]: constants, and items in macros, that once took far too long to compile.

Each is compared with a similar one, by processor time and with the same compiler, so that a busy machine does no harm."""
import os
import resource
import subprocess
import sys
import tempfile

SIZE = 32 << 20
FILE = 'static DATA: {kind} = {macro}!("{macro}.dat"); fn main() {{ println!("{{}}", DATA.len()); }}'
LOOP = """const fn f(t: &[u8]) -> usize {{ let (mut n, mut i) = (0, 0); while i < 300000 {{ if i > {limit} {{ n += 1; }} i += 1; }} n + t.len() }}
static X: usize = f(b"abc"); fn main() {{ println!("{{}}", X); }}"""


def seconds(folder, compiler, name, text):
    """The least processor time of three compilations of `text`, that of all threads."""
    source = os.path.join(folder, name + ".rs")
    with open(source, "w") as file:
        file.write(text)
    times = []
    for _ in range(4):  # the first one may make images, too
        before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime
        command = [*compiler, source, "-o", os.path.join(folder, "program")]
        result = subprocess.run(command, capture_output=True, text=True, timeout=120)
        if result.returncode != 0:
            sys.exit("FAIL: " + result.stderr[-1000:])
        times.append(resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime - before)
    return min(times[1:])


def compare(what, slow, other, most):
    """Has the one been at most `most` times as slow as the other, but for a little?"""
    good = slow <= most * other + 0.05
    print(f"{'ok' if good else 'FAIL'}: {what}: {slow:.2f} s, the other {other:.2f} s")
    return good


def included_files(folder, compiler):
    """`include_bytes!` made a formatted text of each byte."""
    times = {}
    for macro, data, kind in ("include_str", b"abcdefg\n", "&str"), ("include_bytes", bytes(range(248, 256)), "&[u8]"):
        with open(os.path.join(folder, macro + ".dat"), "wb") as file:
            file.write(data * (SIZE // len(data)))
        times[macro] = seconds(folder, compiler, macro, FILE.format(macro=macro, kind=kind))
    return compare("32 MB as bytes, and as text", times["include_bytes"], times["include_str"], 4)


def loops(folder, compiler):
    """`len` of a slice took as long as 80 other steps of a constant fn."""
    slow = seconds(folder, compiler, "len", LOOP.format(limit="t.len()"))
    other = seconds(folder, compiler, "number", LOOP.format(limit="3"))
    return compare("a loop with `len`, and without", slow, other, 5)


def calls_in_an_expansion(folder, compiler):
    """Each call of a macro that makes items, in the body of a fn that another macro made, read all of that to its end, for a `use` that brings the name: a first build of tokio took 6 s."""
    items = "\n".join(f"pub fn f{i}(x: u32) -> u32 {{ item! {{ const C: u32 = {i}; }} x + C }}" for i in range(6000))
    item = "macro_rules! item { ($i:item) => { $i } }\n"
    made = seconds(folder, compiler, "made", f"{item}macro_rules! items {{ ($($t:tt)*) => {{ $($t)* }} }}\nitems! {{ {items} }}\nfn main() {{}}")
    plain = seconds(folder, compiler, "plain", f"{item}{items}\nfn main() {{}}")
    return compare("6000 calls of a macro in an expansion, and outside", made, plain, 5)


def file_in_an_expansion(folder, compiler):
    """The same for a call in a file that an expansion asks for: all between the text of the file and that of the expansion was read, 139 million empty places."""
    with open(os.path.join(folder, "other.rs"), "w") as file:
        file.write("pub fn f() -> u32 { item! { const C: u32 = 3; } C }")
    item = "macro_rules! item { ($i:item) => { $i } }\n"
    made = seconds(folder, compiler, "asks", f"{item}macro_rules! file {{ ($n:ident) => {{ mod $n; }} }}\nfile!(other);\nfn main() {{ other::f(); }}")
    plain = seconds(folder, compiler, "names", f"{item}mod other;\nfn main() {{ other::f(); }}")
    return compare("a file that a macro asks for, and one of `mod`", made, plain, 2)


def main():
    compiler = [os.path.abspath(sys.argv[1]), *sys.argv[2:]]
    with tempfile.TemporaryDirectory() as folder:
        results = [included_files(folder, compiler), loops(folder, compiler), calls_in_an_expansion(folder, compiler), file_in_an_expansion(folder, compiler)]
    sys.exit(not all(results))


main()
