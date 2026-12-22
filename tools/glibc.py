#!/usr/bin/env python3
"""glibc.py DIR > core/src/glibc.txt : the names that a program made for glibc 2.17 on x86-64 can use, with library and version, for elf.rs.
DIR has ld, libanl, libc, libdl, libm, libpthread, libresolv, librt and libutil .abilist from sysdeps/unix/sysv/linux/x86_64/64/nptl/ of glibc's tag
glibc-2.17 (https://sourceware.org/git/glibc.git, mirror https://github.com/bminor/glibc). Only names and version numbers are taken.
Of several versions the newest counts, as for any linker; of several libraries libc (what threads need as well has a stand-in there)."""
import re, sys
LIBS = [('libc', 'libc.so.6'), ('libm', 'libm.so.6'), ('libpthread', 'libpthread.so.0'), ('libdl', 'libdl.so.2'), ('librt', 'librt.so.1'), ('libutil', 'libutil.so.1'), ('libresolv', 'libresolv.so.2'), ('libanl', 'libanl.so.1'), ('ld', 'ld-linux-x86-64.so.2')]
at = {}
for lib, so in LIBS:
    here = {}
    for l in open(f'{sys.argv[1]}/{lib}.abilist'):
        if l[0] != ' ': m = re.fullmatch(r'GLIBC_([\d.]+)\n', l); v = m and tuple(map(int, m[1].split('.'))); continue
        n, kind, *_ = l.split()
        if v and kind in 'FD' and v <= (2, 17): assert re.fullmatch(r'\w+', n), n; here[n] = max(here.get(n, v), v)
    assert here, lib
    for n, v in here.items(): at.setdefault(n, (so, v))
order = [so for _, so in LIBS]
sets = sorted(set(at.values()), key=lambda x: (order.index(x[0]), x[1]))
assert len(sets) < 90 and len(at) > 2000
print(*(f'{so}:GLIBC_{".".join(map(str, v))}' for so, v in sets))
for n in sorted(at): print(n + ' ' + chr(33 + sets.index(at[n])))
