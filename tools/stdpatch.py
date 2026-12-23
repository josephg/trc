#!/usr/bin/env python3
"""stdpatch.py COMPILER RUST TARGET=DIR.. > core/src/lib/std.patch : what tools/realstd.sh has changed in the library, for `--std real`. DIR: its output for that target. The form is told in core/src/realstd.rs."""
import collections, os, subprocess, sys
cc, rust = sys.argv[1:3]; dirs = dict(x.split('=', 1) for x in sys.argv[3:])
def edits(old, new):
    old, new = old.split(b'\n'), new.split(b'\n'); assert len(new) >= len(old); l = []
    more = new[len(old) - 1:-1] if len(new) > len(old) else []
    for i, (a, b) in enumerate(zip(old[:-1], new)):
        if a == b: continue
        if not b.strip(): l.append((i + 1, 0, None)); continue
        p = 0
        while p < min(len(a), len(b)) and a[p] == b[p]: p += 1
        q = 0
        while q < min(len(a), len(b)) - p and a[-1 - q] == b[-1 - q]: q += 1
        # Whole characters.
        while p and p < len(a) and a[p] & 0xc0 == 0x80: p -= 1
        while q and a[-q] & 0xc0 == 0x80: q -= 1
        l.append((i + 1, p, f'{i + 1} {p} {len(a) - q - p} {b[p:len(b) - q].decode()}'.rstrip(' ') if b[p:len(b) - q].strip() == b'' else f'{i + 1} {p} {len(a) - q - p} {b[p:len(b) - q].decode()}'))
    return l + [(1 << 30, i, '+' + x.decode()) for i, x in enumerate(more)]
sets = {t: set() for t in dirs}
for t, d in dirs.items():
    for c, parts in dict(core=['core', 'stdarch/crates/core_arch', 'portable-simd/crates/core_simd'], alloc=['alloc'], std=['std', 'backtrace', 'portable-simd/crates/std_float']).items():
        top = f'{d}/{c}/library'
        for x in parts:
            for at, _, l in os.walk(f'{top}/{x}/src'):
                for n in l:
                    p = os.path.relpath(f'{at}/{n}', top); a, b = open(f'{rust}/library/{p}', 'rb').read(), open(f'{top}/{p}', 'rb').read()
                    if n.endswith('.rs') and a != b: sets[t] |= {(p, *e) for e in edits(a, b)}
version = subprocess.run(['rustc', '-vV'], capture_output=True, text=True).stdout; field = lambda n: next(l.split(': ')[1] for l in version.splitlines() if l.startswith(n))
total = subprocess.run([cc, '--rust-src', rust, '--print', 'std-sum'], capture_output=True, text=True, check=True).stdout.strip()
print('rust', field('release'), field('commit-hash'), total)
by = collections.defaultdict(list)
for e in set().union(*sets.values()): by[tuple(t for t in sorted(dirs) if e in sets[t])].append(e)
# First what counts for all, so that the line with all targets is always there.
by.setdefault(tuple(sorted(dirs)), [])
for ts in sorted(by, key=lambda t: (-len(t), t)):
    print('?', *ts); file = None; l = sorted(by[ts], key=lambda e: (e[0], e[1], e[2])); i = 0
    while i < len(l):
        p, n, _, x = l[i]
        if p != file: print('=', p); file = p
        i += 1
        if x is not None: print(x); continue
        m = n
        while i < len(l) and l[i][0] == p and l[i][1] == m + 1 and l[i][3] is None: m += 1; i += 1
        print(f'{n}-{m}')
