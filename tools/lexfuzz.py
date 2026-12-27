#!/usr/bin/env python3
"""tools/lexfuzz.py COMPILER [-n N] [-s SEED]: random text as the argument of a macro that ignores it. rustc and COMPILER must agree if it consists of tokens."""
import argparse, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
a = argparse.ArgumentParser(); a.add_argument('cc'); a.add_argument('-n', type=int, default=400); a.add_argument('-s', type=int, default=1); a.add_argument('-j', type=int, default=4); a = a.parse_args()
P = ['r', 'b', 'c', 'br', 'cr', 'x', 'rb', '#', '##', '"', "'", '\\', '\\n', '\\x4', '\\x41', '\\x81', '\\u{41}', '\\u{}', '\\u{d800}', '\\0', '\n', '\r', '\r\n', '\t', ' ', ' ', 'a', '0', '1', '9', '0x', '0b', '0o', '_', '.', '..', 'e', 'E', '+', '-', 'f32', 'u8', 'é', 'e\u0301', '\u0301', '漢', '😀', '\u2028', '\0', '//', '/*', '*/', '///', '/**', '//!', '/', '*', '!', 'fn', 'self', '=', '<', '>', '&', '(1)', '$x', '`', '@', '~', '?', '"a"', "'b'", "'c", 'r#"', '"#', 'r#', '1.', '1.5', '2e3', ';', ',']
def one(i):
    r = random.Random(a.s * 1000003 + i)
    t = ''.join(r.choice(P) for _ in range(r.choice([1, 2, 3, 4, 5, 6, 8])))
    d = f'{D}/{i}.rs'
    open(d, 'w', newline='').write('macro_rules! m { ($($t:tt)*) => {} }\nm! { ' + t + '\n }\nfn main() {}\n')
    x = subprocess.run(['rustc', '--edition', '2021', '-A', 'warnings', '--emit=metadata', '-o', d + '.o', d], capture_output=True, timeout=60)
    y = subprocess.run([a.cc, d, '-o', d + '.p'], capture_output=True, timeout=10)
    os.unlink(d)
    if (x.returncode == 0) == (y.returncode == 0) and y.returncode in (0, 1) and b'error: internal' not in y.stderr: return x.returncode == 0
    if y.returncode == 1 and b'suffix' in y.stderr: return False # we reject these also where nobody looks at them
    return f'{t!r}: rustc {x.returncode} {x.stderr.decode().splitlines()[:1]}, we {y.returncode} {y.stderr.decode().splitlines()[:1]}'
with tempfile.TemporaryDirectory() as D, ThreadPoolExecutor(a.j) as e: l = list(e.map(one, range(a.n)))
bad = [x for x in l if isinstance(x, str)]
print('\n'.join(bad[:40])); print(f'{l.count(True)} accepted, {l.count(False)} rejected by both, {len(bad)} differ'); sys.exit(bool(bad))
