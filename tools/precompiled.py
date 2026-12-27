#!/usr/bin/env python3
"""precompiled.py [--target T] [-j N] COMPILER FILE.. [-- FLAG..]: compiles every program twice, with the code of the library that is in its image and without
(--no-precompiled), and compares the bytes; and that with it one thread makes the same as eight. A program that is wrong must be so both ways, with the same message.
A compiler that ends by a signal, with another code than 0 and 1 or not at all is a failure, also if it does so every time.
A test may be a directory with a main.rs, and may say `// flags: ..`, `// edition: ..`, or `// other bytes without images: REASON`. Design: docs/design/precompiled.md."""
import os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
os.environ['RUSTC_BOOTSTRAP'] = '1'  # for features and `-Z`
a = sys.argv[1:]; extra = []
if '--' in a: i = a.index('--'); a, extra = a[:i], a[i + 1:]
def opt(n, d):
    if n not in a: return d
    i = a.index(n); v = a[i + 1]; del a[i:i + 2]; return v
target, jobs = opt('--target', None), int(opt('-j', 4))
cc, files = a[0], a[1:]
if target: extra += ['--target', target]
# Else the first ones make them, and say so between their errors.
if subprocess.run([cc, '--make-std', *(extra[i + 1] for i, x in enumerate(extra) if x == '--target')], stdin=subprocess.DEVNULL).returncode:
    sys.exit('precompiled: THE IMAGES OF THE LIBRARY FAIL')
tmp = tempfile.TemporaryDirectory()
def one(f):
    src = os.path.join(f, 'main.rs') if os.path.isdir(f) else f
    text = open(src, errors='replace').read()
    m = re.search(r'^// flags: (.*)', text, re.M)
    flags = (m[1].split() if m else []) + extra
    edition = re.search(r'^// edition: *(\d+)', text, re.M)
    if edition: flags += ['--edition', edition[1]]
    out, res = os.path.join(tmp.name, re.sub(r'\W', '_', f)), []
    ways = [['-j8'], ['--no-precompiled', '-j8'], ['-j1']]
    # Lines within macros of the library only its image knows exactly: they are left out of the first comparison.
    if '-g' in flags: ways = [w + ['-C', 'strip=debuginfo'] for w in ways[:2]] + [['-j8'], ['-j1']]
    for more in ways:
        try: r = subprocess.run([cc, src, '-o', out] + flags + more, capture_output=True, timeout=60)
        except subprocess.TimeoutExpired: res.append(('endless', b'')); continue
        if r.returncode: res.append((r.returncode, re.sub(rb'\(\d+\) panicked', b'panicked', r.stderr)))
        else: res.append((0, open(out, 'rb').read())); os.unlink(out)
    for r, how in zip(res, map(' '.join, ways)):
        if r[0] not in (0, 1): return 'CRASH', f, f'{how}: exit {r[0]}: ' + r[1].decode(errors='replace')[:300]
    if re.search(r'^// other bytes without images: ', text, re.M) and res[0][0] == res[1][0] == 0: res[1] = res[0]
    # Ours are right but for those in folders for wrong ones: the same error both ways would say nothing of the code. Some are for one system only,
    # and as tests some have others in them that do not compile.
    elsewhere = '--target' in extra and re.search(r'/run_(linux|freebsd|libc)/|/08_mul_usize', f) or '--test' in extra
    if res[0][0] and not elsewhere and re.search(r'(^|/)tests/(run|core|realstd|panic)', f): return 'REJECTED', f, res[0][1].decode(errors='replace')[:300]
    if res[0] == res[1] and res[-2 if len(res) == 4 else 0] == res[-1]: return 'same' if res[0][0] == 0 else 'same error', f, ''
    if res[1] != res[0]:
        what = [r[1].decode(errors='replace')[:300] if r[0] else f'{len(r[1])} bytes' for r in res[:2]]
        return 'DIFFERENT', f, f'with: {what[0]}; without: {what[1]}'
    return 'DIFFERENT', f, '-j1 and -j8'
n, BAD = {}, ('DIFFERENT', 'CRASH', 'REJECTED')
with ThreadPoolExecutor(jobs) as p:
    for k, f, why in p.map(one, files):
        n[k] = n.get(k, 0) + 1
        if k in BAD: print(f'{k} {f}: {why}', flush=True)
print(', '.join(f'{v} {k}' for k, v in sorted(n.items())))
sys.exit(any(k in n for k in BAD) or not n)
