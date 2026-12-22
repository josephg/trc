# Writes a dynamically linked x86-64 ELF by hand: no libc.so, stub, crt1.o or linker is read.
# usage: mkelf.py out versioned|plain
import struct, sys
out, mode = sys.argv[1:3]
B = 0x400000
syms = [("__libc_start_main", "GLIBC_2.34"), ("puts", "GLIBC_2.2.5"), ("malloc", "GLIBC_2.2.5"), ("exit", "GLIBC_2.2.5"), ("stat", "GLIBC_2.33")]
st = b"\0"; off = {}
def s(x):
    global st
    if x not in off: off[x] = len(st); st += x.encode() + b"\0"
    return off[x]
for n, v in syms: s(n); s(v)
s("libc.so.6")
def elfhash(n):
    h = 0
    for c in n.encode():
        h = (h << 4) + c; g = h & 0xf0000000
        if g: h ^= g >> 24
        h &= ~g & 0xffffffff
    return h
vers = sorted({v for _, v in syms}); vidx = {v: i + 2 for i, v in enumerate(vers)}
interp = b"/lib64/ld-linux-x86-64.so.2\0"
dynsym = bytes(24) + b"".join(struct.pack("<IBBHQQ", s(n), 0x12, 0, 0, 0, 0) for n, _ in syms)
versym = struct.pack("<H", 0) + b"".join(struct.pack("<H", vidx[v]) for _, v in syms)
verneed = struct.pack("<HHIII", 1, len(vers), s("libc.so.6"), 16, 0)
for i, v in enumerate(vers): verneed += struct.pack("<IHHII", elfhash(v), 0, vidx[v], s(v), 16 if i + 1 < len(vers) else 0)
hash_ = struct.pack("<IIII", 1, len(syms) + 1, 1, 0) + b"".join(struct.pack("<I", i + 2 if i + 1 < len(syms) else 0) for i in range(len(syms)))
msg = b"hello from glibc, no stubs\0"
P = 0x1000
pos = 64 + 56 * 6; at = {}; ro = bytearray()
def put(n, b, al=8):
    global pos
    while pos % al: pos += 1; ro.append(0)
    at[n] = pos; ro.extend(b); pos += len(b)
for n, b in [("interp", interp), ("dynsym", dynsym), ("str", st), ("versym", versym), ("verneed", verneed), ("hash", hash_), ("msg", msg)]: put(n, b)
GOT = 0x2000; DYN = GOT + 8 * len(syms)
put("rela", b"".join(struct.pack("<QQq", B + GOT + 8 * i, (i + 1) << 32 | 6, 0) for i in range(len(syms))))  # R_X86_64_GLOB_DAT
assert pos < P
code = bytearray()
def rel(op, target): code.extend(op); code.extend(struct.pack("<i", target - (P + len(code) + 4)))
got = {n: GOT + 8 * i for i, (n, _) in enumerate(syms)}
# _start: xor ebp,ebp; mov r9,rdx; pop rsi; mov rdx,rsp; and rsp,-16; push rax; push rsp; xor r8,r8; xor ecx,ecx; lea rdi,[main]; call [__libc_start_main]; hlt
code.extend(bytes.fromhex("31ed4989d15e4889e24883e4f050544531c031c9"))
MAIN = P + 0x80
rel(b"\x48\x8d\x3d", MAIN); rel(b"\xff\x15", got["__libc_start_main"]); code.append(0xf4)
code.extend(b"\xcc" * (0x80 - len(code)))
code.extend(b"\x50\xbf\x64\0\0\0"); rel(b"\xff\x15", got["malloc"])
rel(b"\x48\x8d\x3d", at["msg"]); rel(b"\xff\x15", got["puts"]); code.extend(b"\xbf\x07\0\0\0"); rel(b"\xff\x15", got["exit"])
d = [(1, s("libc.so.6")), (4, B + at["hash"]), (5, B + at["str"]), (6, B + at["dynsym"]), (7, B + at["rela"]), (8, 24 * len(syms)), (9, 24), (10, len(st)), (11, 24), (24, 0)]
if mode == "versioned": d += [(0x6ffffff0, B + at["versym"]), (0x6ffffffe, B + at["verneed"]), (0x6fffffff, 1)]
dyn = b"".join(struct.pack("<QQ", *x) for x in d + [(0, 0)])
ph = lambda t, f, o, sz, al: struct.pack("<IIQQQQQQ", t, f, o, B + o, B + o, sz, sz, al)
hd = b"\x7fELF\2\1\1" + bytes(9) + struct.pack("<HHIQQQIHHHHHH", 2, 62, 1, B + P, 64, 0, 0, 64, 56, 6, 0, 0, 0)
hd += ph(3, 4, at["interp"], len(interp), 1) + ph(1, 4, 0, pos, P) + ph(1, 5, P, len(code), P) + ph(1, 6, GOT, 8 * len(syms) + len(dyn), P) + ph(2, 6, DYN, len(dyn), 8) + ph(0x6474e551, 6, 0, 0, 16)
f = bytearray(0x2000 + 8 * len(syms) + len(dyn)); f[0:len(hd)] = hd; f[64 + 56 * 6:64 + 56 * 6 + len(ro)] = ro; f[P:P + len(code)] = code; f[DYN:] = dyn
open(out, "wb").write(f)
