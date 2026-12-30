#!/usr/bin/env python3
"""Makes core/src/neon.txt: what a `simd_*` intrinsic, or a name of LLVM's that core_arch declares, is in instructions of arm64, see docs/design/simd.md.

    tools/simdtab.py > core/src/neon.txt

Needs rust-src and the system's assembler. A line is a name without its types, its operands and result, then for each variant its types and the words.
Operands: v the next of v0, v1, ..; x the next of x16, x17; p a pointer, in x16; r, l the number for a shift to the right, to the left; L the same, all lanes of a vector;
n a number that must be 0; i0..: a number at that bit; B, H, S, D the number of a lane, for ld1 and others; _ nothing. Result: v what is in v0; x in x16; 2 to 4: as many registers from v0 on; k a struct with its fields in v0, v1; - none.
"""
import re, os, subprocess, tempfile, collections
import rustversion  # rustc of the version that we follow
CORE = subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip() + '/lib/rustlib/src/rust/library/stdarch/crates/core_arch/src'
names = {}
for d in ('aarch64', 'arm_shared'):
    for p, _, l in os.walk(f'{CORE}/{d}'):
        if '/sve' in p: continue
        for t in (open(f'{p}/{n}').read().replace('*const ()', '*const u8') for n in l if n.endswith('.rs')):
            for m in re.finditer(r'((?:#\[[^\]]*\]\s*)+)(?:pub )?(?:safe |unsafe )?fn\s+\w+\s*\(([^)]*)\)\s*(?:->\s*([^;{]+?)\s*)?;', t):
                for a in re.finditer(r'link_name\s*=\s*"llvm\.([^"]+)"', m[1]):
                    before = m[1][:a.start()]; before = before[before.rfind('#['):]
                    if 'target_arch = "arm"' in before and 'aarch64' not in before: continue
                    names.setdefault(a[1], ([x.split(':', 1)[1].strip() for x in m[2].split(',') if ':' in x], m[3] or ''))

BITS = 'bhsd'
def ty(t):
    """Of a type of core_arch or a number: (letter, bits of a lane, lanes; 0 for a number)."""
    if m := re.match(r'(int|uint|poly|float)(\d+)x(\d+)(?:x\d)?_t$', t): return {'int': 'i', 'uint': 'u', 'poly': 'u', 'float': 'f'}[m[1]], int(m[2]), int(m[3])
    if m := re.match(r'([iupf])(\d+)$', t): return m[1], int(m[2]), 0
def reg(t, n, plain=False):
    """Register `n` as one of that type. With one lane it is a number."""
    k, b, l = t; c = BITS[(b // 8).bit_length() - 1]
    return f'v{n}.{l}{c}' if l > 1 or plain and l else f'{c}{n}'
def bytes_of(t, n): return f'v{n}.{t[1] * t[2] // 8}b'

# Those whose first operand is also the result.
TIED = re.compile(r'neon\.([us]+dot|\w*mmla|sqrdml[as]h|tbx\d|vcmla.*|fml[as]l2?|vs[lr]i|suqadd|usqadd)$|crypto\.(aes[ed]|sha1(c|m|p|su.)|sha256.*|sha512.*|sm3(partw.|tt..)|sm4e)$')
NAME = {'neon.vcvtfp2fxs': 'fcvtzs', 'neon.vcvtfp2fxu': 'fcvtzu', 'neon.vcvtfxs2fp': 'scvtf', 'neon.vcvtfxu2fp': 'ucvtf', 'neon.vsli': 'sli', 'neon.vsri': 'sri', 'fptosi.sat': 'fcvtzs', 'fptoui.sat': 'fcvtzu', 'nearbyint': 'frinti', 'roundeven': 'frintn',
    'neon.scalar.sqxtn': 'sqxtn', 'neon.scalar.uqxtn': 'uqxtn', 'neon.sqdmulls.scalar': 'sqdmull', 'neon.pmull64': 'pmull'}
SHIFT = {**{f'neon.{x}': 'r' for x in 'rshrn sqrshrn sqrshrun sqshrn sqshrun uqrshrn uqshrn vcvtfp2fxs vcvtfp2fxu vcvtfxs2fp vcvtfxu2fp vsri'.split()}, 'neon.vsli': 'l', 'neon.sqshlu': 'L'}
def llvm(f, args, ret):
    """(operands and result, assembly) of the LLVM intrinsic of family `f`."""
    op = NAME.get(f) or f.split('.')[1 if '.' in f else 0]; op = NAME.get(f, f.split('.')[-1])
    a, r = [ty(x) for x in args], ty(ret)
    if f in ('irg', 'gmi', 'addg', 'subp', 'ldg', 'stg'): # Tags of memory. How far `addg` goes is in it, what it adds to the tag is 0.
        return {'irg': ('xx>x', 'irg x16, x16, x17'), 'gmi': ('xx>x', 'gmi x16, x16, x17'), 'addg': ('xi10>x', 'addg x16, x16, #0, #0'), 'subp': ('xx>x', 'subp x16, x16, x17'), 'ldg': ('xx>x', 'ldg x16, [x17]'), 'stg': ('xx>-', 'stg x16, [x17]')}[f]
    if f in ('rndr', 'rndrrs'): return '>k', f'mrs x16, {f}; cset w17, eq; fmov d0, x16; fmov d1, x17'
    if 'f16' in args + [ret] and not any(x and x[2] for x in a + [r]):
        # Of numbers alone the integer has 16 bits in its register, too, but where one is made for a larger one.
        if re.match(r'neon\.fcvt', f) and r[1] > 16: return 'v>x', f'{op} {"x" if r[1] == 64 else "w"}16, h0'
        if op in ('scvtf', 'ucvtf', 'fcvtzs', 'fcvtzu'): return 'vr>v', f'{op} h0, h0, #16'
        if op in ('facge', 'facgt'): return 'vv>v', f'{op} h0, h0, h1'
    if re.match(r'crc32', f): return 'xx>x', f'{op} w16, w16, {"x17" if op.endswith("x") else "w17"}'
    if f in ('dmb', 'dsb', 'isb'): return 'i8>-', {'dmb': '.long 0xd50330bf', 'dsb': '.long 0xd503309f', 'isb': '.long 0xd50330df'}[f]
    if f == 'hint': return 'i5>-', 'nop'
    if f == 'prefetch': return 'p___>-', 'nop'
    if f == 'fjcvtzs': return 'v>x', 'fjcvtzs w16, d0'
    if not f.startswith('neon.') and not f.startswith('crypto.') and f not in NAME and not f.startswith('frint'): return None
    if f.startswith('crypto.'):
        q = lambda x, n: reg(x, n) if x[2] else f's{n}'
        if op in ('sha1h',): return 'v>v', 'sha1h s0, s0'
        if op in ('sha1c', 'sha1m', 'sha1p'): return 'vvv>v', f'{op} q0, s1, v2.4s'
        if op in ('sha256h', 'sha256h2', 'sha512h', 'sha512h2'): return 'vvv>v', f'{op} q0, q1, v2.{"4s" if "256" in op else "2d"}'
        if op.startswith(('bcax', 'eor3')): return 'vvv>v' , f'{op[:4]} v0.16b, v0.16b, v1.16b, v2.16b'
        if op == 'sm3ss1': return 'vvv>v', 'sm3ss1 v0.4s, v0.4s, v1.4s, v2.4s'
        if op.startswith('sm3tt'): return 'vvvi12>v', f'{op} v0.4s, v1.4s, v2.s[0]'
        if op == 'xar': return 'vvi10>v', 'xar v0.2d, v0.2d, v1.2d, #0'
        rs = [reg(x, i) for i, x in enumerate(a)]
        return 'v' * len(a) + '>v', f'{op} ' + ', '.join(rs if TIED.match(f) or len(rs) == 1 and False else ['v0.' + rs[0].split('.')[1]] + rs)
    if m := re.match(r'neon\.vluti([24])', f):
        # Tables in one or two registers; which part of the last one has the indices is in it.
        n = len(a) - 2; c = BITS[r[1] // 16]
        return f'{"v" * (n + 1)}i{ {("2", "b"): 13, ("2", "h"): 12, ("4", "b"): 14, ("4", "h"): 13}[m[1], c]}>v', f'luti{m[1]} v0.{r[2]}{c}, {{' + ', '.join(f'v{i}.{r[2]}{c}' for i in range(n)) + f'}}, v{n}[0]'
    if op.startswith(('fmlal', 'fmlsl')): return 'vvv>v', f'{op} {reg(r, 0)}, v1.{r[2]}h, v2.{r[2]}h'
    if m := re.match(r'neon\.(ld|st)([1-4])(lane|r|x[2-4])?$', f):
        way, k, how = m[1], int(m[2]), m[3] or ''
        v = ty(ret) if ret and way == 'ld' and ty(ret) else next((x for x in a if x and x[2]), None)
        if way == 'ld' and not v: v = ty(re.sub(r'x\d_t$', '_t', ret))
        if not v: return None
        b, l = v[1], v[2]; c = BITS[(b // 8).bit_length() - 1]
        n = int(how[1]) if how.startswith('x') else k
        regs = '{' + ', '.join(f'v{i}.{l}{c}' for i in range(n)) + '}'
        if how == 'lane': regs = '{' + ', '.join(f'v{i}.{c}' for i in range(n)) + '}[0]'
        if l == 1 and not how: k = 1
        s = f'{way}{1 if how.startswith("x") else k}{"r" if how == "r" else ""} {regs}, [x16]'
        kinds = ('v' * n if way == 'st' or how == 'lane' else '') + (c.upper() if how == 'lane' else '') + 'p'
        return f'{kinds}>{n if way == "ld" else "-"}', s
    if m := re.match(r'neon\.tb([lx])([1-4])$', f):
        x, n = m[1] == 'x', int(m[2])
        l = a[-1][2]
        return 'v' * (n + x + 1) + '>v', f'tb{m[1]} v0.{l}b, {{' + ', '.join(f'v{i + x}.16b' for i in range(n)) + f'}}, v{n + x}.{l}b'
    sh = SHIFT.get(f)
    if f == 'neon.pmull64': return 'vv>v', 'pmull v0.1q, v0.1d, v1.1d'
    if f in ('neon.abs',): return 'v>v', 'abs d0, d0'
    if re.search(r'neon\.(vcmla|vcadd)\.rot(\d+)', f):
        op, rot = f.split('.')[1][1:], f.split('.rot')[1]; op = 'f' + op
        return 'v' * len(a) + '>v', f'{op} ' + ', '.join([reg(r, 0)] * (op == 'fcadd') + [reg(x, i) for i, x in enumerate(a)]) + f', #{rot}'
    if re.match(r'neon\.f?(\w*v|)$', f) or re.match(r'neon\.(\w+lv|f(max|min)(nm)?v|faddv)$', f):
        op = {'faddv': 'faddp', 'saddlv': 'saddlv', 'uaddlv': 'uaddlv'}.get(op, op)
        x = a[0]
        if op == 'faddp' and x[2] == 4: return 'v>v', 'faddp v0.4s, v0.4s, v0.4s; faddp s0, v0.2s'
        if op.startswith('f') and x[2] == 2: op = op[:-1] + 'p' if op.endswith('v') else op
        if op.endswith('lv') and x[1:] == (32, 2): return 'v>v', f'{op[0]}addlp v0.1d, v0.2s'
        d = {8: 'h', 16: 's', 32: 'd', 64: 'd'}[x[1]] if op.endswith('lv') else BITS[(x[1] // 8).bit_length() - 1]
        return 'v>v', f'{op} {d}0, {reg(x, 0)}'
    if sh:
        k = 'v' * (len(a) - 1); w = ret.startswith('f') or args[0].startswith('f')
        if op in ('scvtf', 'ucvtf', 'fcvtzs', 'fcvtzu'): return f'{k}{sh}>v', f'{op} {reg(r, 0)}, {reg(a[0], 0)}, #{a[0][1]}'
        if op == 'sli': return f'{k}l>v', f'sli {reg(r, 0)}, {reg(a[1], 1)}, #0'
        if op == 'sri': return f'{k}r>v', f'sri {reg(r, 0)}, {reg(a[1], 1)}, #{a[0][1]}'
        if op == 'sqshlu': return 'vL>v', f'sqshlu {reg(r, 0)}, {reg(a[0], 0)}, #0'
        return f'{k}r>v', f'{op} {reg(r, 0)}, {reg(a[0], 0)}, #{r[1]}'
    if op in ('saddlp', 'uaddlp') and r[2] == 1: return 'v>v', f'{op} v0.1d, v0.2s'
    # A number that is no vector goes through the same registers.
    rs = [reg(x, i) for i, x in enumerate(a)]
    return 'v' * len(a) + '>v', f'{op} ' + ', '.join(rs if TIED.match(f) else [reg(r, 0)] + rs)

rows = collections.OrderedDict()
def row(name, types, kinds, asm): rows.setdefault((name, kinds), []).append((types, asm))
skipped = collections.Counter()
for n in sorted(names):
    m = re.match(r'((?:aarch64\.)?)(.*?)((?:\.(?:v\d+)?[iufp]\d+)*)$', n); f, types = m[2], m[3]
    x = llvm(f, *names[n])
    if x: row(m[1] + f, types, *x)
    else: skipped[f] += 1

# The `simd_*`: by the types of the operands, with `u` and `i` apart.
ALL = [(b, n) for b in (8, 16, 32, 64) for n in (64 // b, 128 // b)]
INT = [(k, b, n) for k in 'iu' for b, n in ALL]; FLT = [('h', 16, 4), ('h', 16, 8), ('f', 32, 2), ('f', 32, 4), ('f', 64, 1), ('f', 64, 2)]
def key(t): return f'.v{t[2]}{t[0]}{t[1]}'
def T(t, n=0): return reg(t, n)
def each(name, kinds, types, f):
    for t in types:
        s = f(t)
        if s: row(name, key(t), kinds, s)
two = lambda op, op1=None: lambda t: f'{op} {T(t)}, {T(t)}, {T(t, 1)}'
one = lambda op: lambda t: f'{op} {T(t)}, {T(t)}'
flip = lambda op: lambda t: f'{op} {T(t)}, {T(t, 1)}, {T(t)}'
no64 = [t for t in INT if t[1] != 64]; S = [t for t in INT if t[0] == 'i']; U = [t for t in INT if t[0] == 'u']
each('simd_add', 'vv>v', INT, two('add')); each('simd_sub', 'vv>v', INT, two('sub')); each('simd_mul', 'vv>v', no64, two('mul')); each('simd_neg', 'v>v', INT, one('neg'))
for n, o in dict(add='fadd', sub='fsub', mul='fmul', div='fdiv').items(): each('simd_' + n, 'vv>v', FLT, two(o))
# With a signalling NaN the instruction gives NaN and not the other operand: so both are made quiet first.
quiet = lambda op: lambda t: f'{op} {T(t, 1)}, {T(t, 1)}, {T(t, 1)}; {op} {T(t)}, {T(t)}, {T(t)}; ' + two(op)(t)
each('simd_minimum_number_nsz', 'vv>v', FLT, quiet('fminnm')); each('simd_maximum_number_nsz', 'vv>v', FLT, quiet('fmaxnm'))
for n, o in dict(neg='fneg', fabs='fabs', fsqrt='fsqrt', ceil='frintp', floor='frintm', trunc='frintz', round='frinta', round_ties_even='frintn').items(): each('simd_' + n, 'v>v', FLT, one(o))
for n, o in {'and': 'and', 'or': 'orr', 'xor': 'eor'}.items(): each('simd_' + n, 'vv>v', INT, lambda t: f'{o} {bytes_of(t, 0)}, {bytes_of(t, 0)}, {bytes_of(t, 1)}')
for n in ('add', 'sub'): each(f'simd_saturating_{n}', 'vv>v', S, two('sq' + n)); each(f'simd_saturating_{n}', 'vv>v', U, two('uq' + n))
each('simd_shl', 'vv>v', INT, two('ushl')); each('simd_shr', 'vv>v', S, lambda t: f'neg {T(t, 1)}, {T(t, 1)}; ' + two('sshl')(t)); each('simd_shr', 'vv>v', U, lambda t: f'neg {T(t, 1)}, {T(t, 1)}; ' + two('ushl')(t))
each('simd_eq', 'vv>v', INT, two('cmeq')); each('simd_eq', 'vv>v', FLT, two('fcmeq'))
no = lambda f: lambda t: f'{f(t)}; mvn {bytes_of(t, 0)}, {bytes_of(t, 0)}'
each('simd_ne', 'vv>v', INT, no(two('cmeq'))); each('simd_ne', 'vv>v', FLT, no(two('fcmeq')))
for l, o, f in ((S, 'cmgt', 'cmge'), (U, 'cmhi', 'cmhs'), (FLT, 'fcmgt', 'fcmge')): each('simd_gt', 'vv>v', l, two(o)); each('simd_ge', 'vv>v', l, two(f)); each('simd_lt', 'vv>v', l, flip(o)); each('simd_le', 'vv>v', l, flip(f))
each('simd_select', 'vvv>v', INT + FLT, lambda t: f'bsl {bytes_of(t, 0)}, {bytes_of(t, 1)}, {bytes_of(t, 2)}')
each('simd_fma', 'vvv>v', FLT, lambda t: (f'fmla {T(t, 2)}, {T(t)}, {T(t, 1)}' if t[2] > 1 else 'fmadd d2, d0, d1, d2') + '; mov v0.16b, v2.16b')
each('simd_ctlz', 'v>v', no64, one('clz')); each('simd_ctpop', 'v>v', [t for t in INT if t[1] == 8], one('cnt')); each('simd_bitreverse', 'v>v', [t for t in INT if t[1] == 8], one('rbit'))
each('simd_bswap', 'v>v', [t for t in INT if t[1] != 8], lambda t: f'rev{t[1]} {bytes_of(t, 0)}, {bytes_of(t, 0)}')
each('simd_splat', 'x>v', INT + FLT[:2], lambda t: f'dup v0.{t[2]}{BITS[(t[1] // 8).bit_length() - 1]}, {"x" if t[1] == 64 else "w"}16' if t[1:] != (64, 1) else 'fmov d0, x16')
each('simd_splat', 'v>v', FLT[2:], lambda t: f'dup v0.{t[2]}{BITS[(t[1] // 8).bit_length() - 1]}, v0.{BITS[(t[1] // 8).bit_length() - 1]}[0]' if t[2] > 1 else 'fmov d0, d0')
def reduce(o, l, fl):
    def f(t):
        c = BITS[(t[1] // 8).bit_length() - 1]
        if t[2] == 1: return 'fmov d0, d0'
        if t[1] == 64: return f'addp d0, v0.2d' if o == 'add' else None
        if t[2] == 2: return f'{o}p v0.2s, v0.2s, v0.2s'
        return f'{o}v {c}0, {T(t)}'
    return f
each('simd_reduce_add_unordered', 'v>v', INT, reduce('add', 0, 0))
for n in ('max', 'min'): each(f'simd_reduce_{n}', 'v>v', S, reduce('s' + n, 0, 0)); each(f'simd_reduce_{n}', 'v>v', U, reduce('u' + n, 0, 0)); each(f'simd_reduce_{n}', 'v>v', FLT, lambda t: 'fmov d0, d0' if t[2] == 1 else f'f{n}nm{"p" if t[2] == 2 else "v"} {BITS[(t[1] // 8).bit_length() - 1]}0, {T(t)}')
each('simd_reduce_add_ordered', 'vn>v', INT, reduce('add', 0, 0))
# From one type of lanes to another, by both.
def cast(a, b):
    (ka, ba, n), (kb, bb, _) = a, b; s = 's' if ka == 'i' else 'u'; r = lambda b, i=0: reg(('', b, n), i)
    if 'h' in (ka, kb):
        # Those to twice or half as many bits, or as many.
        if ka == kb: return 'mov v0.16b, v0.16b'
        if ka == 'h' and kb == 'f': return 'fcvtl v0.4s, v0.4h' if (bb, n) == (32, 4) else None
        if ka == 'f': return 'fcvtn v0.4h, v0.4s' if (ba, n) == (32, 4) else None
        if ba != bb: return None
        return f'{s}cvtf {r(bb)}, {r(ba)}' if kb == 'h' else f'fcvtz{"s" if kb == "i" else "u"} {r(bb)}, {r(ba)}'
    if ka != 'f' and kb != 'f':
        if ba == bb: return 'fmov d0, d0' if ba * n == 64 else 'mov v0.16b, v0.16b'
        if bb == 2 * ba and bb * n == 128: return f'{s}xtl {r(bb)}, {r(ba)}'
        if ba == 2 * bb and ba * n == 128: return f'xtn {r(bb)}, {r(ba)}'
        if bb == 4 * ba and bb * n == 128: return None
    elif ka == kb: return 'mov v0.16b, v0.16b' if ba == bb else 'fcvtl v0.2d, v0.2s' if (ba, n) == (32, 2) else 'fcvtn v0.2s, v0.2d' if (ba, n) == (64, 2) else None
    elif ba == bb: return f'{s}cvtf {r(bb)}, {r(ba)}' if kb == 'f' else f'fcvtz{"s" if kb == "i" else "u"} {r(bb)}, {r(ba)}'
for n in ('simd_cast', 'simd_as'):
    for a in INT + FLT:
        for b in INT + FLT + [('f', 32, 1)]:
            if a[2] == b[2] and (s := cast(a, b)): row(n, key(b) + key(a), 'v>v', s)

# What it all is in words.
text, l = [], []
for (name, kinds), vs in rows.items():
    for types, asm in vs:
        for s in asm.split(';'): text.append(s.strip())
with tempfile.TemporaryDirectory() as d:
    open(f'{d}/a.s', 'w').write('.arch_extension crc\n' * 0 + '\n'.join(text) + '\n')
    r = subprocess.run(['clang', '-c', '-target', 'arm64-apple-macos13', '-march=armv8.6-a+aes+sha2+sha3+sm4+dotprod+i8mm+fp16+crc+fp16fml+memtag+rng+faminmax+lut+fp8', f'{d}/a.s', '-o', f'{d}/a.o'], capture_output=True, text=True)
    if r.returncode: raise SystemExit(r.stderr[:4000])
    out = subprocess.check_output(['otool', '-t', '-X', f'{d}/a.o'], text=True)
words = [w for line in out.splitlines() for w in line.split() if len(w) == 8 and not line.startswith('Contents')]
assert len(words) == len(text), (len(words), len(text))
print(f'made by tools/simdtab.py from {len(names)} names of LLVM\'s in core_arch; do not edit')
at = 0
for (name, kinds), vs in rows.items():
    o = []
    for types, asm in vs:
        n = asm.count(';') + 1; o.append((types or '.') + ' ' + '+'.join(words[at:at + n])); at += n
    print(name, kinds, ' '.join(o))
import sys
print('not there:', ' '.join(f'{k}:{v}' for k, v in sorted(skipped.items())), file=sys.stderr)
