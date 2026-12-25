#!/usr/bin/env python3
"""tests/slow_constants.py COMPILER [ARGS..]: constants that once took far too long to compile.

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


def main():
    compiler = [os.path.abspath(sys.argv[1]), *sys.argv[2:]]
    with tempfile.TemporaryDirectory() as folder:
        results = [included_files(folder, compiler), loops(folder, compiler)]
    sys.exit(not all(results))


main()
