#!/usr/bin/env python3
"""fbsd.py DIR > core/src/fbsd.txt : the names that a program made for the FreeBSD release whose base.txz is unpacked in DIR can use, with library and version, for elf.rs.
We take 12.0 (http://ftp-archive.freebsd.org/pub/FreeBSD-Archive/old-releases/amd64/12.0-RELEASE/base.txz; only lib/ and usr/lib/*.so.* are needed). Only names and versions are taken,
from the dynamic symbols of the libraries themselves: the lists in FreeBSD's sources (Symbol.map) also name what does not exist on every machine.
Of several versions the default counts, as for any linker; of several libraries libc (what threads need as well has a stand-in there)."""
import os, struct, sys
LIBS = ['libc.so.7', 'libm.so.5', 'libthr.so.3', 'librt.so.1']
def exports(path):
    """name -> version of what an ELF file defines, without what is hidden or private."""
    b = open(path, 'rb').read(); shoff, = struct.unpack_from('<Q', b, 40); n, = struct.unpack_from('<H', b, 60)
    sec = [struct.unpack_from('<IIQQQQIIQQ', b, shoff + i * 64) for i in range(n)]; by = {s[1]: s for s in sec}
    text = lambda s, o: b[sec[s][4] + o:b.index(b'\0', sec[s][4] + o)].decode()
    d, at, vers = by[0x6ffffffd], by[0x6ffffffd][4], {}
    for _ in range(d[7]): _, _, i, _, _, aux, step = struct.unpack_from('<HHHHIII', b, at); vers[i] = text(d[6], struct.unpack_from('<I', b, at + aux)[0]); at += step
    s, r = by[11], {}
    for i in range(1, s[5] // 24):
        name, info, _, shndx, _, _ = struct.unpack_from('<IBBHQQ', b, s[4] + i * 24); v, = struct.unpack_from('<H', b, by[0x6fffffff][4] + i * 2)
        if shndx and shndx != 0xfff1 and info >> 4 in (1, 2) and v < 0x8000 and v > 1 and 'private' not in vers[v]: r[text(s[6], name)] = vers[v]
    return r
at = {}
for so in LIBS:
    p = next(p for p in (f'{sys.argv[1]}/{d}/{so}' for d in ('lib', 'usr/lib')) if os.path.exists(p))
    here = exports(p); assert here, so
    for n, v in here.items(): at.setdefault(n, (so, v))
sets = sorted(set(at.values()), key=lambda x: (LIBS.index(x[0]), x[1]))
assert len(sets) < 90 and len(at) > 2000
print(*(f'{so}:{v}' for so, v in sets))
for n in sorted(at): print(n + ' ' + chr(33 + sets.index(at[n])))
