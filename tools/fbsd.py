#!/usr/bin/env python3
"""fbsd.py DIR core/src : writes fbsd.txt and fbsd_more.txt there. fbsd.txt : the names that a program made for the FreeBSD release whose base.txz is unpacked in DIR can use, with library and version, for elf.rs.
We take 14.4 (https://download.freebsd.org/releases/amd64/amd64/14.4-RELEASE/base.txz, its sha256 is in MANIFEST there; only lib/ and usr/lib/*.so.* are needed). Only names and versions are taken,
from the dynamic symbols of the libraries themselves: the lists in FreeBSD's sources (Symbol.map) also name what does not exist on every machine.
Of several versions the default counts, as for any linker; of several libraries libc (what threads need as well has a stand-in there).
fbsd_more.txt has what else a linker finds, by names alone: a line for each library, first those that std and the crate libc name in any case, then the private names of the four."""
import os, struct, sys
LIBS = ['libc.so.7', 'libm.so.5', 'libthr.so.3', 'librt.so.1']
MORE = ['libutil.so.9', 'libexecinfo.so.1', 'libkvm.so.7', 'libmemstat.so.3', 'libprocstat.so.1', 'libdevstat.so.7']
def exports(path, private=False):
    """name -> version of what an ELF file defines, without what is hidden, or private if that is not asked for."""
    b = open(path, 'rb').read(); shoff, = struct.unpack_from('<Q', b, 40); n, = struct.unpack_from('<H', b, 60)
    sec = [struct.unpack_from('<IIQQQQIIQQ', b, shoff + i * 64) for i in range(n)]; by = {s[1]: s for s in sec}
    text = lambda s, o: b[sec[s][4] + o:b.index(b'\0', sec[s][4] + o)].decode()
    d, vers = by.get(0x6ffffffd), {}
    at = d and d[4]
    for _ in range(d[7] if d else 0): _, _, i, _, _, aux, step = struct.unpack_from('<HHHHIII', b, at); vers[i] = text(d[6], struct.unpack_from('<I', b, at + aux)[0]); at += step
    s, r = by[11], {}
    for i in range(1, s[5] // 24):
        name, info, _, shndx, _, _ = struct.unpack_from('<IBBHQQ', b, s[4] + i * 24); v = struct.unpack_from('<H', b, by[0x6fffffff][4] + i * 2)[0] if d else 0
        if not shndx or shndx == 0xfff1 or info >> 4 not in (1, 2) or v >= 0x8000: continue
        if private or v > 1 and 'private' not in vers[v]: r[text(s[6], name)] = vers.get(v)
    return r
def file(so): return next(p for p in (f'{sys.argv[1]}/{d}/{so}' for d in ('lib', 'usr/lib')) if os.path.exists(p))
at = {}
for so in LIBS:
    here = exports(file(so)); assert here, so
    for n, v in here.items(): at.setdefault(n, (so, v))
sets = sorted(set(at.values()), key=lambda x: (LIBS.index(x[0]), x[1]))
assert len(sets) < 90 and len(at) > 2000
with open(f'{sys.argv[2]}/fbsd.txt', 'w') as f:
    print(*(f'{so}:{v}' for so, v in sets), file=f)
    for n in sorted(at): print(n + ' ' + chr(33 + sets.index(at[n])), file=f)
known = set(at)
with open(f'{sys.argv[2]}/fbsd_more.txt', 'w') as f:
    for so in MORE + LIBS:
        # Of the sections and the start of the library itself.
        new = sorted(n for n in set(exports(file(so), True)) - known if n not in ('_init', '_fini') and not n.startswith(('__start_', '__stop_')))
        known.update(new)
        if new: print(so, *new, file=f)
