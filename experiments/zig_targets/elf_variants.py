# usage: patch.py mkelf.py mkelf2.py; mkelf2.py out versioned floor|weak|weak0|strong. Variants of mkelf.py: floor (old versions, pthread_create from libpthread.so.0), weak / strong reference to a version glibc does not have; weak0 = weak without version.
import sys
s = open(sys.argv[1]).read()
def r(a, b):
    global s
    assert a in s, a
    s = s.replace(a, b)
r('import struct, sys', 'import struct, sys\nvar = sys.argv[3]')
r('("__libc_start_main", "GLIBC_2.34")', '("__libc_start_main", "GLIBC_2.2.5")')
r('("stat", "GLIBC_2.33")]', '("pthread_create", "PT_2.2.5") if var == "floor" else ("nosuchfn", "GLIBC_2.99")]')
r('for n, v in syms: s(n); s(v)', 'for n, v in syms: s(n); s(v)\ns("GLIBC_2.2.5"); s("libpthread.so.0")')
r('s(n), 0x12, 0, 0, 0, 0)', 's(n), 0x22 if n == "nosuchfn" else 0x12, 0, 0, 0, 0)')
a = s.index('verneed = '); b = s.index('hash_ =')
s = s[:a] + '''def need(lib, vs, last):
    b = struct.pack("<HHIII", 1, len(vs), s(lib), 16, 0 if last else 16 + 16 * len(vs))
    for i, v in enumerate(vs):
        real = v.replace("PT_", "GLIBC_"); b += struct.pack("<IHHII", elfhash(real), 2 if var == "weak" and v == "GLIBC_2.99" else 0, vidx[v], s(real), 16 if i + 1 < len(vs) else 0)
    return b
c = [v for v in vers if v[0] == "G"]; p = [v for v in vers if v[0] == "P"]
verneed = need("libc.so.6", c, not p) + (need("libpthread.so.0", p, True) if p else b"")
''' + s[b:]
r('(0x6fffffff, 1)]', '(0x6fffffff, 2 if p else 1)] + ([(1, s("libpthread.so.0"))] if p else [])')
r('struct.pack("<H", vidx[v]) for', 'struct.pack("<H", 1 if var == "weak0" and v == "GLIBC_2.99" else vidx[v]) for')
r('c = [v for v in vers if v[0] == "G"]', 'c = [v for v in vers if v[0] == "G" and not (var == "weak0" and v == "GLIBC_2.99")]')
open(sys.argv[2], "w").write(s)
