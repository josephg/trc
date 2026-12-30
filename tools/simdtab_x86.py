#!/usr/bin/env python3
"""Makes core/src/sse.txt: what a `simd_*` intrinsic, or a name of LLVM's that core_arch declares, is in instructions of x86-64, see docs/design/simd.md.

    tools/simdtab_x86.py > core/src/sse.txt

Needs clang. A line is a name, its operands and result, then for each variant its types, the level of features that it needs, and the bytes, where `ii` is a number and `jj` the second one; `i1`, `i2` and `i3` are the higher bytes of a long one.
`r0` changes the byte before it: the first number, here that of a tile, is in it from its bit 3 on. `m0` is the same from bit 0 on. `r1`, `m1`, `r2`, `m2`: the second and the third number.
Operands: v the next of xmm0, xmm1, .. (or ymm); x the next of rax, r11, rcx; i a number of 8 bits; j the same below 8; k a vector whose lanes all are that number; u one whose lanes are all the same, as v but only the first; 1, 2, 4, 8 that number; _ nothing.
Result: v what is in xmm0; x in rax; t a pair in rax and r11; k a struct of a number in rax and vectors in xmm0, xmm1, ..; - none. After `y` the upper halves of registers have been used.
Levels: 0 SSE2, 1 SSSE3, 2 SSE4.1, 3 SSE4.2, 4 AVX, 5 AVX2, 6 AVX with FMA. A name of LLVM's needs none: who calls it has the feature.
"""
import re, os, subprocess, tempfile, collections
rows = collections.OrderedDict()
def row(name, kinds, types, level, asm): rows.setdefault((name, kinds), []).append((types or '.', level, asm))

def seq(y, l):
    """Instructions, written as `op first second [number]` where the first is also the result; `=op result operand [number]` without that; `!` as they are. `y`: 0 as SSE has them, 1 with VEX, 2 for 256 bits."""
    o = []
    r = 'ymm' if y == 2 else 'xmm'
    for s in l.split('; '):
        s = s.strip()
        if s.startswith('!'): o.append(s[1:]); continue
        eq = s.startswith('='); w = s.lstrip('=').split()
        op, a = w[0], [r + x if x.isdigit() and i < 2 else x for i, x in enumerate(w[1:])]
        # A shift by a number has one register in SSE.
        if eq and not y and re.fullmatch('ps[lr][la][wdq]', op): del a[1]
        o.append(f'v{op} ' + ', '.join(a if eq else [a[0]] + a) if y else f'{op} ' + ', '.join(a))
    return '; '.join(o)

# Lanes: kind, bits, count, for 64, 128 and 256 bits.
def lanes(k, b): return [(k, b, z // b) for z in (64, 128, 256) if z // b > 0]
def key(t): return f'.v{t[2]}{t[0]}{t[1]}'
L = {8: 'b', 16: 'w', 32: 'd', 64: 'q'}; P = {32: 'ps', 64: 'pd'}
def each(name, kinds, ts, f):
    """`f(type)` gives the level for 128 bits and the instructions, which are the same for 256 with AVX2, or AVX if they are for floats."""
    for t in ts:
        for x in lanes(*t):
            r = f(x)
            if not r: continue
            level, s = r[:2]
            if x[1] * x[2] == 256: row(name, kinds, key(x), max(level, 4 if t[0] == 'f' and len(r) < 3 else 5), 'y' + seq(2, s))
            else: row(name, kinds, key(x), level, seq(1 if level > 5 else 0, s))
I = [(k, b) for k in 'iu' for b in (8, 16, 32, 64)]; S = [t for t in I if t[0] == 'i']; U = [t for t in I if t[0] == 'u']; F = [('f', 32), ('f', 64)]
for n in ('add', 'sub'):
    each(f'simd_{n}', 'vv>v', I, lambda t: (0, f'p{n}{L[t[1]]} 0 1')); each(f'simd_{n}', 'vv>v', F, lambda t: (0, f'{n}{P[t[1]]} 0 1'))
    each(f'simd_saturating_{n}', 'vv>v', I[:2] + I[4:6], lambda t: (0, f'p{n}{"us" if t[0] == "u" else "s"}{L[t[1]]} 0 1'))
for n in ('mul', 'div'): each(f'simd_{n}', 'vv>v', F, lambda t: (0, f'{n}{P[t[1]]} 0 1'))
each('simd_mul', 'vv>v', I, lambda t: {16: (0, 'pmullw 0 1'), 32: (2, 'pmulld 0 1')}.get(t[1]))
each('simd_mul', 'vv>v', I, lambda t: (0, '=pshufd 2 0 0xf5; =pshufd 3 1 0xf5; pmuludq 0 1; pmuludq 2 3; =pshufd 0 0 8; =pshufd 2 2 8; punpckldq 0 2') if t[1:] == (32, 4) else None)
for n, o in (('and', 'pand'), ('or', 'por'), ('xor', 'pxor')): each(f'simd_{n}', 'vv>v', I, lambda t: (0, f'{o} 0 1'))
for n, a, b, q in (('shl', 'psll', 'psll', 1), ('shr', 'psrl', 'psra', 1)):
    each(f'simd_{n}', 'vk>v', I, lambda t: (0, f'={b if t[0] == "i" else a}{L[t[1]]} 0 0 II') if t[1] > 8 and not (t[1] == 64 and t[0] == 'i' and n == 'shr') else None)
    for t in I:
        for x in lanes(*t):
            if t[1] == 8 or t[1] == 64 and t[0] == 'i' and n == 'shr': continue
            o = f'{b if t[0] == "i" else a}{L[t[1]]}'
            row(f'simd_{n}', 'vu>v', key(x), 5 if x[1] * x[2] == 256 else 0, f'yv{o} ymm0, ymm0, xmm1' if x[1] * x[2] == 256 else f'{o} xmm0, xmm1')
    for t in I:
        if t[1] < 32 or t[1] == 64 and t[0] == 'i' and n == 'shr': continue
        op = f'{b if t[0] == "i" else a}v{L[t[1]]} 0 1'
        for x in lanes(*t): row(f'simd_{n}', 'vv>v', key(x), 5, ('y' if x[1] * x[2] == 256 else '') + seq(2 if x[1] * x[2] == 256 else 1, op))
ONES = 'pcmpeqd 2 2; '; NOT = '; pcmpeqd 2 2; pxor 0 2'
FLIP = {8: None, 16: None, 32: ONES + '=pslld 2 2 31; pxor 0 2; pxor 1 2; ', 64: ONES + '=psllq 2 2 63; pxor 0 2; pxor 1 2; '}
def cmp(o):
    def f(t):
        k, b, _ = t; c = L[b]
        if k == 'f': return (0, {'eq': f'cmpeq{P[b]} 0 1', 'ne': f'cmpneq{P[b]} 0 1', 'lt': f'cmplt{P[b]} 0 1', 'le': f'cmple{P[b]} 0 1', 'gt': f'cmplt{P[b]} 1 0; =movaps 0 1', 'ge': f'cmple{P[b]} 1 0; =movaps 0 1'}[o])
        if o in ('eq', 'ne'): return (2 if b == 64 else 0, f'pcmpeq{c} 0 1' + (NOT if o == 'ne' else ''))
        lv = 3 if b == 64 else 0; swap = o in ('lt', 'ge'); no = o in ('le', 'ge')
        a = f'pcmpgt{c} 1 0; =movdqa 0 1' if swap else f'pcmpgt{c} 0 1'
        if k == 'i': return (lv, a + (NOT if no else ''))
        if b < 32:
            # What is left after a subtraction that stops at 0.
            s = f'psubus{c} 1 0; =movdqa 0 1' if swap or False else f'psubus{c} 0 1'
            le = s + f'; pxor 2 2; pcmpeq{c} 0 2'
            return (0, le + ('' if no else '; pcmpeqd 2 2; pxor 0 2'))
        return (lv, FLIP[b] + a + ('; pcmpeqd 2 2; pxor 0 2' if no else ''))
    return f
for o in ('eq', 'ne', 'lt', 'le', 'gt', 'ge'): each(f'simd_{o}', 'vv>v', I + F, cmp(o))
for n in ('min', 'max'):
    f = lambda t: {('i', 8): 2, ('i', 16): 0, ('i', 32): 2, ('u', 8): 0, ('u', 16): 2, ('u', 32): 2}.get(t[:2])
    for x in (n, 'i' + n): each(f'simd_{x}', 'vv>v', I, lambda t: (f(t), f'p{n}{"s" if t[0] == "i" else "u"}{L[t[1]]} 0 1') if f(t) is not None else None)
each('simd_neg', 'v>v', I, lambda t: (0, f'pxor 1 1; psub{L[t[1]]} 1 0; =movdqa 0 1'))
each('simd_neg', 'v>v', F, lambda t: (0, f'pcmpeqd 1 1; =psll{L[t[1]]} 1 1 {t[1] - 1}; xorps 0 1', 2)); each('simd_fabs', 'v>v', F, lambda t: (0, f'pcmpeqd 1 1; =psrl{L[t[1]]} 1 1 1; andps 0 1', 2))
each('simd_abs', 'v>v', S, lambda t: (1, f'=pabs{L[t[1]]} 0 0') if t[1] < 64 else None)
each('simd_fsqrt', 'v>v', F, lambda t: (0, f'=sqrt{P[t[1]]} 0 0'))
for n, i in dict(floor=9, ceil=10, trunc=11, round_ties_even=8).items(): each(f'simd_{n}', 'v>v', F, lambda t: (2, f'=round{P[t[1]]} 0 0 {i}'))
for n in ('fma', 'relaxed_fma'): each(f'simd_{n}', 'vvv>v', F, lambda t: (6, f'!vfmadd213{P[t[1]]} {"ymm" if t[1] * t[2] == 256 else "xmm"}0, ' + ('ymm1, ymm2' if t[1] * t[2] == 256 else 'xmm1, xmm2')))
SEL = 'andps 1 0; andnps 0 2; orps 0 1'
for t in I + F:
    for x in lanes(*t): row('simd_select', 'vvv>v', key(x), 4 if x[1] * x[2] == 256 else 0, ('y' if x[1] * x[2] == 256 else '') + seq(2 if x[1] * x[2] == 256 else 0, SEL))
for t in I:
    b = t[1]; h = {8: 'movd xmm0, eax; punpcklbw xmm0, xmm0; pshuflw xmm0, xmm0, 0; punpcklqdq xmm0, xmm0', 16: 'movd xmm0, eax; pshuflw xmm0, xmm0, 0; punpcklqdq xmm0, xmm0', 32: 'movd xmm0, eax; pshufd xmm0, xmm0, 0', 64: 'movq xmm0, rax; punpcklqdq xmm0, xmm0'}[b]
    for x in lanes(*t): row('simd_splat', 'x>v', key(x), 4 if b * x[2] == 256 else 0, h if b * x[2] < 256 else 'y' + h + '; vinsertf128 ymm0, ymm0, xmm0, 1')
for t in F:
    h = {32: 'shufps xmm0, xmm0, 0', 64: 'unpcklpd xmm0, xmm0'}[t[1]]
    for x in lanes(*t): row('simd_splat', 'v>v', key(x), 4 if t[1] * x[2] == 256 else 0, h if t[1] * x[2] < 256 else 'y' + h + '; vinsertf128 ymm0, ymm0, xmm0, 1')
for t in I:
    b = t[1]
    row('simd_bitmask', 'v>x', key((t[0], b, 128 // b)), 0, {8: 'pmovmskb eax, xmm0', 16: 'pxor xmm1, xmm1; packsswb xmm0, xmm1; pmovmskb eax, xmm0', 32: 'movmskps eax, xmm0', 64: 'movmskpd eax, xmm0'}[b])
    if b != 16: row('simd_bitmask', 'v>x', key((t[0], b, 256 // b)), {8: 5}.get(b, 4), {8: 'yvpmovmskb eax, ymm0', 32: 'yvmovmskps eax, ymm0', 64: 'yvmovmskpd eax, ymm0'}[b])
def cast(n):
    # Without `pmovzx`, and to what is narrower: the upper bits go.
    up = {8: 'bw', 16: 'wd', 32: 'dq'}
    for ka, a in I:
        for kb, b in I:
            c = 128 // max(a, b); x = []; w = a
            if a < b:
                while w < b:
                    if ka == 'u': x += ['pxor 1 1', f'punpckl{up[w]} 0 1']
                    elif w < 32: x += [f'punpckl{up[w]} 0 0', f'=psra{L[2 * w]} 0 0 {w}']
                    else: x += ['=movdqa 1 0', '=psrad 1 1 31', 'punpckldq 0 1']
                    w *= 2
            elif a > b:
                if a == 64: x.append('=pshufd 0 0 8'); w = 32
                if w == 32 and b == 16: x += ['=pshuflw 0 0 8', '=pshufhw 0 0 8', '=pshufd 0 0 8']
                elif b == 8: x += ['pcmpeqd 1 1', f'=psrl{L[w]} 1 1 {w - 8}', 'pand 0 1'] + (['packssdw 0 0'] if w == 32 else []) + ['packuswb 0 0']
            if x and b * c >= 16: row(n, 'v>v', key((kb, b, c)) + key((ka, a, c)), 0, seq(0, '; '.join(x)))
    for ka, a in I:
        for kb, b in I:
            for z in (64, 128, 256):
                c = z // b
                if a * c < 16 or a * c > 256: continue
                if a == b: row(n, 'v>v', key((kb, b, c)) + key((ka, a, c)), 4 if z == 256 else 0, 'yvmovaps ymm0, ymm0' if z == 256 else 'movaps xmm0, xmm0')
                elif a < b:
                    s = f'pmov{"s" if ka == "i" else "z"}x{L[a]}{L[b]}'
                    row(n, 'v>v', key((kb, b, c)) + key((ka, a, c)), 5 if z == 256 else 2, f'yv{s} ymm0, xmm0' if z == 256 else f'{s} xmm0, xmm0')
    for c, z in ((2, 0), (4, 0), (8, 4)):
        y = 'ymm' if z else 'xmm'; v = 'yv' if z else ''
        row(n, 'v>v', f'.v{c}f32.v{c}i32', z, f'{v}cvtdq2ps {y}0, {y}0')
        if n == 'simd_cast': row(n, 'v>v', f'.v{c}i32.v{c}f32', z, f'{v}cvttps2dq {y}0, {y}0')
    row(n, 'v>v', '.v2f64.v2i32', 0, 'cvtdq2pd xmm0, xmm0'); row(n, 'v>v', '.v4f64.v4i32', 4, 'yvcvtdq2pd ymm0, xmm0'); row(n, 'v>v', '.v2f64.v2f32', 0, 'cvtps2pd xmm0, xmm0'); row(n, 'v>v', '.v4f64.v4f32', 4, 'yvcvtps2pd ymm0, xmm0')
    row(n, 'v>v', '.v2f32.v2f64', 0, 'cvtpd2ps xmm0, xmm0'); row(n, 'v>v', '.v4f32.v4f64', 4, 'yvcvtpd2ps xmm0, ymm0')
    if n == 'simd_cast': row(n, 'v>v', '.v2i32.v2f64', 0, 'cvttpd2dq xmm0, xmm0'); row(n, 'v>v', '.v4i32.v4f64', 4, 'yvcvttpd2dq xmm0, ymm0')
cast('simd_cast'); cast('simd_as')
# `f16`: who has them as vectors has F16C.
row('simd_cast', 'v>v', '.v4f32.v4h16', 4, 'vcvtph2ps xmm0, xmm0'); row('simd_cast', 'v>v', '.v8f32.v8h16', 4, 'yvcvtph2ps ymm0, xmm0')
each('simd_mul', 'vv>v', I, lambda t: (0, '=movdqa 2 0; =psrlq 2 2 32; pmuludq 2 1; =movdqa 3 1; =psrlq 3 3 32; pmuludq 3 0; paddq 2 3; =psllq 2 2 32; pmuludq 0 1; paddq 0 2') if t[1] == 64 else None)
each('simd_shr', 'vk>v', I[3:4], lambda t: (0, '=pshufd 1 0 0xf5; =psrad 1 1 31; pxor 0 1; =psrlq 0 0 II; pxor 0 1'))
# 64 bits compared by halves.
for o, x, no in (('gt', '01', 0), ('le', '01', 1), ('lt', '10', 0), ('ge', '10', 1)):
    a, b = x
    f = f'=movdqa 2 {b}; psubq 2 {a}; =movdqa 3 {a}; pcmpeqd 3 {b}; pand 2 3; pcmpgtd {a} {b}; por {a} 2{"; =movdqa 0 1" if a == "1" else ""}; =psrad 0 0 31; =pshufd 0 0 0xf5' + (NOT if no else '')
    row(f'simd_{o}', 'vv>v', '.v2i64', 0, seq(0, f)); row(f'simd_{o}', 'vv>v', '.v2u64', 0, seq(0, FLIP[64] + f))
for o in ('eq', 'ne'):
    for t in ('.v2i64', '.v2u64'): row(f'simd_{o}', 'vv>v', t, 0, seq(0, 'pcmpeqd 0 1; =pshufd 1 0 0xb1; pand 0 1' + (NOT if o == 'ne' else '')))
for o, i in (('or', 'por'), ('and', 'pand'), ('xor', 'pxor')):
    for k, b in I[2:4] + I[6:]:
        h = f'=pshufd 1 0 0xee; {i} 0 1' + (f'; =pshufd 1 0 0x55; {i} 0 1' if b == 32 else '')
        end = {32: '; !movd eax, xmm0', 64: '; !movq rax, xmm0'}[b]
        row(f'simd_reduce_{o}', 'v>x', key((k, b, 128 // b)), 0, seq(0, h + end))
        row(f'simd_reduce_{o}', 'v>x', key((k, b, 256 // b)), 4, 'y' + seq(1, f'!vextractf128 xmm1, ymm0, 1; {i} 0 1; ' + h + end.replace('!', '!v')))
for b in (32, 64):
    for y, z in (('xmm', 128), ('ymm', 256)):
        c = 'y' if z == 256 else ''; k = key(('i', b, z // b))
        row('simd_masked_load', 'vxv>v', k, 4, f'{c}vmaskmov{P[b]} {y}2, {y}0, [rax]; vblendv{P[b]} {y}0, {y}1, {y}2, {y}0'); row('simd_masked_store', 'vxv>-', k, 4, f'{c}vmaskmov{P[b]} [rax], {y}0, {y}1')


# Names of LLVM's.
def llvm(names, kinds, asm, y=0):
    for n in names.split(): row('x86.' + n, kinds, None, 0, ('y' if y == 2 else '') + seq(y, asm(n) if callable(asm) else asm))
def op(n):
    p = [x for x in n.split('.')[1:] if x not in ('128', '256')]
    return ''.join(p)
two = lambda n: f'{op(n)} 0 1'; one = lambda n: f'={op(n)} 0 0'; num = lambda n: f'{op(n)} 0 1 II'
llvm('sse.min.ss sse.min.ps sse.max.ss sse.max.ps sse2.max.sd sse2.max.pd sse2.min.sd sse2.min.pd sse2.pmadd.wd sse2.psad.bw sse2.psll.w sse2.psll.d sse2.psll.q sse2.psra.w sse2.psra.d sse2.psrl.w sse2.psrl.d sse2.psrl.q sse2.packsswb.128 sse2.packssdw.128 sse2.packuswb.128 sse2.cvtsd2ss sse2.pavg.b sse2.pavg.w sse2.pmulh.w sse2.pmulhu.w '
     'ssse3.pshuf.b.128 ssse3.pmadd.ub.sw.128 ssse3.pmul.hr.sw.128 ssse3.psign.b.128 ssse3.psign.w.128 ssse3.psign.d.128 sse41.packusdw aesni.aesdec aesni.aesdeclast aesni.aesenc aesni.aesenclast', 'vv>v', lambda n: two(n).replace('pmaddubsw', 'pmaddubsw'))
llvm('sha1msg1 sha1msg2 sha1nexte sha256msg1 sha256msg2', 'vv>v', lambda n: f'{n} 0 1'); llvm('sha1rnds4', 'vvi>v', 'sha1rnds4 0 1 II'); llvm('sha256rnds2', 'vvv>v', '=movaps 3 0; =movaps 0 2; !sha256rnds2 xmm3, xmm1, xmm0; =movaps 0 3')
llvm('avx.min.ps.256 avx.max.ps.256 avx.min.pd.256 avx.max.pd.256 avx2.pmadd.wd avx2.pmadd.ub.sw avx2.pmul.hr.sw avx2.packsswb avx2.packssdw avx2.packuswb avx2.packusdw avx2.psad.bw avx2.pavg.b avx2.pavg.w avx2.pmulh.w avx2.pmulhu.w avx2.psign.b avx2.psign.w avx2.psign.d avx2.psllv.d.256 avx2.psllv.q.256 avx2.psrav.d.256 avx2.psrlv.d.256 avx2.psrlv.q.256 avx2.pshuf.b aesni.aesenc.256 aesni.aesenclast.256 aesni.aesdec.256 aesni.aesdeclast.256', 'vv>v', two, 2)
llvm('avx2.psllv.d avx2.psllv.q avx2.psrav.d avx2.psrlv.d avx2.psrlv.q', 'vv>v', two, 1)
llvm('avx2.psll.w avx2.psll.d avx2.psll.q avx2.psra.w avx2.psra.d avx2.psrl.w avx2.psrl.d avx2.psrl.q', 'vv>v', lambda n: f'!v{op(n)} ymm0, ymm0, xmm1', 2)
llvm('avx2.permd avx2.permps', 'vv>v', lambda n: f'!v{op(n)} ymm0, ymm1, ymm0', 2)
llvm('sse.rcp.ss sse.rcp.ps sse.rsqrt.ss sse.rsqrt.ps sse2.cvtps2dq sse2.cvtpd2dq sse2.cvttpd2dq sse2.cvttps2dq sse41.phminposuw aesni.aesimc', 'v>v', one); llvm('avx.rcp.ps.256 avx.rsqrt.ps.256', 'v>v', one, 2)
llvm('avx.cvt.ps2dq.256', 'v>v', '=cvtps2dq 0 0', 2); llvm('avx.cvtt.ps2dq.256', 'v>v', '=cvttps2dq 0 0', 2); llvm('avx.cvt.pd2dq.256', 'v>v', '!vcvtpd2dq xmm0, ymm0', 2); llvm('avx.cvtt.pd2dq.256', 'v>v', '!vcvttpd2dq xmm0, ymm0', 2)
llvm('sse.cmp.ps sse.cmp.ss sse2.cmp.sd sse2.cmp.pd', 'vvj>v', num); llvm('sse.cmp.ps sse.cmp.ss sse2.cmp.sd sse2.cmp.pd', 'vvi>v', num, 1)
llvm('avx.cmp.pd.256 avx.cmp.ps.256 avx.dp.ps.256 avx2.mpsadbw', 'vvi>v', num, 2); llvm('sse41.insertps sse41.dppd sse41.dpps sse41.mpsadbw sse41.round.sd sse41.round.ss', 'vvi>v', num)
llvm('pclmulqdq vgf2p8affineinvqb.128 vgf2p8affineqb.128', 'vvi>v', lambda n: n.split('.')[0].replace('vgf', 'gf') + ' 0 1 II'); llvm('vgf2p8mulb.128', 'vv>v', 'gf2p8mulb 0 1'); llvm('vgf2p8mulb.256', 'vv>v', 'gf2p8mulb 0 1', 2); llvm('pclmulqdq.256 vgf2p8affineinvqb.256 vgf2p8affineqb.256', 'vvi>v', lambda n: n.split('.')[0].replace('vgf', 'gf') + ' 0 1 II', 2)
llvm('sse41.round.pd sse41.round.ps aesni.aeskeygenassist', 'vi>v', lambda n: f'={op(n)} 0 0 II'); llvm('avx.round.pd.256 avx.round.ps.256', 'vi>v', lambda n: f'={op(n)} 0 0 II', 2)
llvm('vcvtps2ph.128', 'vi>v', '!vcvtps2ph xmm0, xmm0, II'); llvm('vcvtps2ph.256', 'vi>v', '!vcvtps2ph xmm0, ymm0, II', 2)
END = '; !movzx eax, al'
for p, k, o in (('sse', 'ss', 'comi'), ('sse', 'ss', 'ucomi'), ('sse2', 'sd', 'comi'), ('sse2', 'sd', 'ucomi')):
    for c, s in dict(eq='0 1; !setnp cl; !sete al; !and al, cl', neq='0 1; !setp cl; !setne al; !or al, cl', lt='1 0; !seta al', le='1 0; !setae al', gt='0 1; !seta al', ge='0 1; !setae al').items(): llvm(f'{p}.{o}{c}.{k}', 'vv>x', f'{o}{k} {s}' + END)
llvm('sse.cvtss2si sse.cvttss2si sse2.cvtsd2si sse2.cvttsd2si', 'v>x', lambda n: f'!{op(n)} eax, xmm0'); llvm('sse.cvtss2si64 sse.cvttss2si64 sse2.cvtsd2si64 sse2.cvttsd2si64', 'v>x', lambda n: f'!{op(n)[:-2]} rax, xmm0')
llvm('sse.sfence sse2.lfence sse2.mfence sse2.pause avx.vzeroall avx.vzeroupper xend', '>-', lambda n: '!' + n.split('.')[-1])
llvm('sse.stmxcsr sse.ldmxcsr', 'x>-', lambda n: f'!{op(n)} dword ptr [rax]'); llvm('sse2.clflush clflushopt fxsave fxrstor fxsave64 fxrstor64', 'x>-', lambda n: f'!{n.split(".")[-1]} [rax]'); row('prefetch.p0', 'x___>-', None, 0, 'prefetcht0 [rax]')
llvm('sse2.maskmov.dqu', 'vvx>-', '!mov rdi, rax; !maskmovdqu xmm0, xmm1'); llvm('sse3.ldu.dq', 'x>v', '!lddqu xmm0, [rax]'); llvm('avx.ldu.dq.256', 'x>v', '!vlddqu ymm0, [rax]', 2)
llvm('sse41.ptestnzc', 'vv>x', 'ptest 0 1; !seta al' + END); llvm('avx.ptestnzc.256', 'vv>x', '=ptest 0 1; !seta al' + END, 2)
for k in ('ps', 'pd'):
    for n, c in (('z', 'e'), ('c', 'b'), ('nzc', 'a')):
        llvm(f'avx.vtest{n}.{k}.256', 'vv>x', f'=test{k} 0 1; !set{c} al' + END, 2); llvm(f'avx.vtest{n}.{k}', 'vv>x', f'=test{k} 0 1; !set{c} al' + END, 1)
    llvm(f'avx.vpermilvar.{k}.256', 'vv>v', f'permil{k} 0 1', 2); llvm(f'avx.vpermilvar.{k}', 'vv>v', f'permil{k} 0 1', 1)
for e, k, l in (('e', 'vxvxi', '!mov edx, r11d; '), ('i', 'vvi', '')):
    llvm(f'sse42.pcmp{e}strm128', k + '>v', f'{l}!pcmp{e}strm xmm0, xmm1, II'); llvm(f'sse42.pcmp{e}stri128', k + '>x', f'{l}!pcmp{e}stri xmm0, xmm1, II; !mov eax, ecx')
    for c, s in dict(z='e', c='b', s='s', o='o', a='a').items(): llvm(f'sse42.pcmp{e}stri{c}128', k + '>x', f'{l}!pcmp{e}stri xmm0, xmm1, II; !set{s} al' + END)
for b, r in ((8, 'r11b'), (16, 'r11w'), (32, 'r11d')): llvm(f'sse42.crc32.32.{b}', 'xx>x', f'!crc32 eax, {r}')
llvm('sse42.crc32.64.64', 'xx>x', '!crc32 rax, r11')
for n in 'bextr bzhi pdep pext'.split(): llvm(f'bmi.{n}.32', 'xx>x', f'!{n} eax, eax, r11d'); llvm(f'bmi.{n}.64', 'xx>x', f'!{n} rax, rax, r11')
for n, o in (('addcarry', 'adc'), ('subborrow', 'sbb')): llvm(f'{n}.32', 'xxx>t', f'!add al, 0xff; !{o} r11d, ecx; !setb al'); llvm(f'{n}.64', 'xxx>t', f'!add al, 0xff; !{o} r11, rcx; !setb al')
llvm('rdtsc', '>x', '!rdtsc; !shl rdx, 32; !or rax, rdx'); llvm('rdtscp', '>t', '!rdtscp; !shl rdx, 32; !or rax, rdx; !mov r11d, ecx')
for n in ('rdrand', 'rdseed'):
    for b, r in ((16, 'ax'), (32, 'eax'), (64, 'rax')): llvm(f'{n}.{b}', '>t', f'!{n} {r}; !mov r11d, 0; !setb r11b')
for n in 'xsave xrstor xsaveopt xsavec xsaves xrstors xsave64 xrstor64 xsaveopt64 xsavec64 xsaves64 xrstors64'.split(): llvm(n, 'xxx>-', f'!mov rdi, rax; !mov edx, r11d; !mov eax, ecx; !{n} [rdi]')
llvm('xsetbv', 'xxx>-', '!mov edx, r11d; !xchg eax, ecx; !xsetbv'); llvm('xgetbv', 'x>x', '!mov ecx, eax; !xgetbv; !shl rdx, 32; !or rax, rdx')
llvm('xbegin', '>x', '!mov eax, -1; !.byte 0xc7, 0xf8, 0, 0, 0, 0'); llvm('xabort', 'i>-', '!xabort II'); llvm('xtest', '>x', '!xtest; !setne al' + END)
for a in 'dq':
    for e, o in (('d', 'pgather{}d'), ('q', 'pgather{}q'), ('ps', 'gather{}ps'), ('pd', 'gather{}pd')):
        big = e in ('q', 'pd')
        for w in ('', '.256'):
            r, i = 'xmm', 'xmm'
            if w: r, i = ('ymm' if not (a == 'q' and not big) else 'xmm'), ('ymm' if a == 'q' or not big else 'xmm')
            for s in '1248': llvm(f'avx2.gather.{a}.{e}{w}', f'vxvv{s}>v', f'!v{o.format(a)} {r}0, [rax + {i}1*{s}], {r}2', 2 if w else 1)

# Hashes, dot products and keys of newer processors.
llvm('vsha512msg1', 'vv>v', '!vsha512msg1 ymm0, xmm1', 2); llvm('vsha512msg2', 'vv>v', '!vsha512msg2 ymm0, ymm1', 2); llvm('vsha512rnds2', 'vvv>v', '!vsha512rnds2 ymm0, ymm1, xmm2', 2)
llvm('vsm3msg1 vsm3msg2', 'vvv>v', lambda n: f'!{n} xmm0, xmm1, xmm2'); llvm('vsm3rnds2', 'vvvi>v', '!vsm3rnds2 xmm0, xmm1, xmm2, II')
for n in ('vsm4key4', 'vsm4rnds4'): llvm(n + '128', 'vv>v', f'!{n} xmm0, xmm0, xmm1'); llvm(n + '256', 'vv>v', f'!{n} ymm0, ymm0, ymm1', 2)
for n in 'bssd bssds bsud bsuds buud buuds wsud wsuds wusd wusds wuud wuuds'.split(): llvm(f'avx2.vpdp{n}.128', 'vvv>v', f'!vpdp{n} xmm0, xmm1, xmm2'); llvm(f'avx2.vpdp{n}.256', 'vvv>v', f'!vpdp{n} ymm0, ymm1, ymm2', 2)
# Those that AVX-512 brought, for processors that have them without it: `vex` stands for `avx512` in the name.
for n, o in {'vpdpbusd': 'vpdpbusd', 'vpdpbusds': 'vpdpbusds', 'vpdpwssd': 'vpdpwssd', 'vpdpwssds': 'vpdpwssds', 'vpmadd52l.uq': 'vpmadd52luq', 'vpmadd52h.uq': 'vpmadd52huq'}.items():
    llvm(f'vex.{n}.128', 'vvv>v', f'!{{vex}} {o} xmm0, xmm1, xmm2'); llvm(f'vex.{n}.256', 'vvv>v', f'!{{vex}} {o} ymm0, ymm1, ymm2', 2)
llvm('sse4a.extrq sse4a.insertq', 'vv>v', lambda n: f'!{op(n)} xmm0, xmm1'); llvm('sse4a.extrqi', 'vii>v', '!extrq xmm0, II, JJ'); llvm('sse4a.insertqi', 'vvii>v', '!insertq xmm0, xmm1, II, JJ')
llvm('tbm.bextri.u32', 'xi>x', '!bextr eax, eax, LONG'); llvm('tbm.bextri.u64', 'xi>x', '!bextr rax, rax, LONG')
llvm('loadiwkey', 'vvvx>-', '!loadiwkey xmm1, xmm2')
# The last three are 0.
llvm('encodekey128', 'xv>k', '!encodekey128 eax, eax; !movaps xmm3, xmm4'); llvm('encodekey256', 'xvv>k', '!encodekey256 eax, eax')
for n in ('aesenc128kl', 'aesdec128kl', 'aesenc256kl', 'aesdec256kl'):
    llvm(n, 'vx>k', f'!{n} xmm0, [rax]; !sete al' + END); llvm(n.replace('c1', 'cwide1').replace('c2', 'cwide2'), 'xvvvvvvvv>k', f'!{n.replace("c1", "cwide1").replace("c2", "cwide2")} [rax]; !sete al' + END)
llvm('movrsqi', 'x>x', '!movrs al, byte ptr [rax]'); llvm('movrshi', 'x>x', '!movrs ax, word ptr [rax]'); llvm('movrssi', 'x>x', '!movrs eax, dword ptr [rax]'); llvm('movrsdi', 'x>x', '!movrs rax, qword ptr [rax]'); llvm('prefetchrs', 'x>-', '!prefetchrst2 [rax]')
for n in ('vbcstnebf162ps', 'vbcstnesh2ps', 'vcvtneebf162ps', 'vcvtneeph2ps', 'vcvtneobf162ps', 'vcvtneoph2ps'): llvm(n + '128', 'x>v', f'!{n} xmm0, [rax]'); llvm(n + '256', 'x>v', f'!{n} ymm0, [rax]', 2)
llvm('vcvtneps2bf16128', 'v>v', '!{vex} vcvtneps2bf16 xmm0, xmm0'); llvm('vcvtneps2bf16256', 'v>v', '!{vex} vcvtneps2bf16 xmm0, ymm0', 2)
# Tiles: which ones is in the instruction.
llvm('tileloadd64 tileloaddt164 tileloaddrs64 tileloaddrst164', 'ixx>-', lambda n: f'!{n[:-2]} tmmT0, [rax + r11*1]'); llvm('tilestored64', 'ixx>-', '!tilestored [rax + r11*1], tmmT0'); llvm('ldtilecfg sttilecfg', 'x>-', lambda n: f'!{n} [rax]'); llvm('tilerelease', '>-', '!tilerelease'); llvm('tilezero', 'i>-', '!tilezero tmmT0')
llvm('tdpbf16ps tdpbuud tdpbusd tdpbsud tdpbssd tdpfp16ps tcmmimfp16ps tcmmrlfp16ps tdpbf8ps tdpbhf8ps tdphbf8ps tdphf8ps', 'iii>-', lambda n: f'!{n} tmmT0, tmmT1, tmmT2')
for n in 'tilemovrow tcvtrowd2ps tcvtrowps2phh tcvtrowps2phl tcvtrowps2bf16h tcvtrowps2bf16l'.split(): llvm(n, 'ix>v', f'!{n} zmm0, tmmT0, eax', 2); llvm(n + 'i', 'ii>v', f'!{n} zmm0, tmmT0, JJ', 2)

# What it all is in bytes: with some numbers, and once more for each with another, to see where it goes.
flat = [(k, i, asm.lstrip('y')) for k, vs in rows.items() for i, (_, _, asm) in enumerate(vs)]
# Each with two values. Three tiles have to differ.
HOLES = {'II': (1, 6), 'JJ': (1, 6), 'LONG': (0x01010101, 0x06060606), 'T0': (0, 1), 'T1': (2, 3), 'T2': (4, 5)}
def build(other=None):
    def fill(a):
        for h, values in HOLES.items(): a = a.replace(h, str(values[h == other]))
        return a
    with tempfile.TemporaryDirectory() as d:
        open(f'{d}/a.s', 'w').write('.intel_syntax noprefix\n' + ''.join(f'.globl m{i}\nm{i}:\n' + fill(a.replace('; ', '\n')) + '\n' for i, (_, _, a) in enumerate(flat)))
        r = subprocess.run(['clang', '-c', '-target', 'x86_64-unknown-linux-gnu', '-march=sapphirerapids', '-mfma', '-mxsaves', '-mxsavec', '-mrtm', '-mrdseed', '-msse4a', '-mtbm', '-mkl', '-mwidekl', '-msha512', '-msm3', '-msm4', '-mavxvnniint8', '-mavxvnniint16', '-mmovrs', '-mavxvnni', '-mavxifma', '-mavxneconvert', '-mamx-tile', '-mamx-int8', '-mamx-bf16', '-mamx-fp16', '-mamx-complex', '-mamx-fp8', '-mamx-movrs', '-mamx-avx512', f'{d}/a.s', '-o', f'{d}/a.o'], capture_output=True, text=True)
        if r.returncode: raise SystemExit(r.stderr[:4000])
        h = subprocess.check_output(['objdump', '-s', '-j', '.text', f'{d}/a.o'], text=True); t = subprocess.check_output(['objdump', '-t', f'{d}/a.o'], text=True)
    b = ''.join(re.match(r' [0-9a-f]+ ((?:[0-9a-f]+ ){1,4})', l)[1].replace(' ', '') for l in h.splitlines() if re.match(r' [0-9a-f]+ [0-9a-f]', l))
    at = {int(m[2]): int(m[1], 16) for m in re.finditer(r'^([0-9a-f]+) .* m(\d+)$', t, re.M)}
    p = [at[i] for i in range(len(flat))] + [len(b) // 2]
    return [b[2 * p[i]:2 * p[i + 1]] for i in range(len(flat))]
plain = build(); changed = {h: build(h) for h in HOLES}
def holes(i, j):
    """The byte at `j` of the instructions `i`, or which number it is, or what changes it."""
    was = plain[i][j:j + 2]; base = int(was, 16); o = ''
    for h in HOLES:
        now = changed[h][i][j:j + 2]
        assert len(changed[h][i]) == len(plain[i]), flat[i]
        if now == was: continue
        if h in ('II', 'JJ'): return h.lower()
        if h == 'LONG': return 'L_'
        shift = {8: 3, 1: 0}[int(now, 16) ^ int(was, 16)]; base ^= HOLES[h][0] << shift; o += ('r' if shift else 'm') + h[1]
    return f'{base:02x}{o}'
print('made by tools/simdtab_x86.py; do not edit')
i = 0
for (name, kinds), vs in rows.items():
    o = []
    for types, level, asm in vs:
        x = [holes(i, j) for j in range(0, len(plain[i]), 2)]
        for h in HOLES: assert (h in asm) == any(x_.startswith('L_') if h == 'LONG' else x_ == h.lower() or h[1] in x_[2:].replace('r', '').replace('m', '') for x_ in x), (name, asm, x)
        x = ''.join(x).replace('L_' * 4, 'iii1i2i3')
        o.append(f'{types} {level}{"y" if asm.startswith("y") else ""} {x}'); i += 1
    print(name, kinds, ' '.join(o))
