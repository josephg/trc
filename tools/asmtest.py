#!/usr/bin/env python3
"""asmtest.py arm64|x86-64 [CARGO-TEST-BINARY]: our assembler (core/src/asm*.rs) against the system's (clang), line by line, over many operands."""
import sys, subprocess, re, tempfile, os, itertools, random
random.seed(1); arch, exe = sys.argv[1], sys.argv[2]
def arm():
    o = []
    X, W = ['x0', 'x7', 'x30', 'xzr'], ['w0', 'w9', 'w30', 'wzr']
    def rr(names, n, more=('',), sets=(X, W)):
        for a in names:
            for s in sets:
                for m in more: o.append(f'{a} ' + ', '.join(random.choice(s) for _ in range(n)) + m)
    o += 'nop;yield;wfe;wfi;sev;sevl;csdb;clrex;eret;paciasp;autiasp;pacibsp;autibsp;xpaclri;bti;bti c;bti j;bti jc;hint #0;hint #20;hint #34;isb;isb sy;isb #3;ret;ret x3;br x4;blr x30;svc #0;svc 0x80;svc #99;brk #1;brk 0xf003;hlt #5;udf #16;udf #0;hvc #1;smc #2;sb'.split(';')
    o += [f'{a} {b}' for a in ('dmb', 'dsb') for b in 'sy st ld ish ishst ishld nsh nshst nshld osh oshst oshld #5'.split()]
    o += [f'mrs x3, {r}' for r in 'nzcv daif fpcr fpsr tpidr_el0 tpidrro_el0 tpidr_el1 cntfrq_el0 cntpct_el0 cntvct_el0 ctr_el0 dczid_el0 midr_el1 mpidr_el1 revidr_el1 currentel sctlr_el1 pmccntr_el0 dit ssbs rndr rndrrs id_aa64pfr0_el1 id_aa64pfr1_el1 id_aa64zfr0_el1 id_aa64smfr0_el1 id_aa64dfr0_el1 id_aa64isar0_el1 id_aa64isar1_el1 id_aa64isar2_el1 id_aa64mmfr0_el1 id_aa64mmfr1_el1 id_aa64mmfr2_el1 S3_3_C13_C0_2 s3_0_c4_c2_2'.split()]
    o += ['msr nzcv, x1', 'msr fpcr, xzr', 'msr tpidr_el0, x9', 'msr dit, #1', 'msr dit, x4', 'msr ssbs, #0', 'msr daifset, #2', 'msr daifclr, #15', 'msr spsel, #1', 'msr pan, #1', 'dc zva, x1', 'dc civac, x2', 'dc cvac, x2', 'dc cvau, x9', 'dc ivac, x1', 'dc cvap, x3', 'ic ivau, x3', 'ic iallu', 'ic ialluis', 'prfm pldl1keep, [x0]', 'prfm pstl2strm, [x3, #64]', 'prfm plil3keep, [sp, #32760]']
    rr(['mov', 'mvn', 'clz', 'cls', 'rbit', 'rev', 'rev16', 'neg', 'negs', 'cmp', 'cmn', 'tst', 'ngc', 'ngcs'], 2); rr(['rev32'], 2, sets=(X,))
    rr(['add', 'adds', 'sub', 'subs', 'and', 'ands', 'orr', 'eor', 'bic', 'bics', 'orn', 'eon', 'adc', 'adcs', 'sbc', 'sbcs', 'lsl', 'lsr', 'asr', 'ror', 'mul', 'mneg', 'sdiv', 'udiv'], 3)
    rr(['add', 'adds', 'sub', 'subs', 'and', 'ands', 'orr', 'eor', 'bic', 'orn'], 3, (', lsl #3', ', lsr #31', ', asr #1', ', lsl 0')); rr(['and', 'orr', 'eor', 'bics'], 3, (', ror #7',)); rr(['cmp', 'neg', 'tst', 'mvn'], 2, (', lsl #4', ', asr #9'))
    rr(['madd', 'msub'], 4); rr(['smulh', 'umulh'], 3, sets=(X,)); rr(['extr'], 3, (', #5', ', #31'))
    o += ['smull x0, w1, w2', 'umull x3, w4, w30', 'smaddl x0, w1, w2, x3', 'umaddl x0, w1, w2, x3', 'smsubl x0, w1, w2, x3', 'umsubl x9, w1, w2, x3']
    o += ['mov sp, x0', 'mov x0, sp', 'mov wsp, w1', 'mov w1, wsp', 'add sp, sp, #16', 'sub sp, sp, x1', 'add x0, sp, x1, lsl #3', 'add x0, sp, w1, uxtw #2', 'add x0, x1, w2, sxtw', 'add x0, x1, w2, uxtb #1', 'sub x0, x1, w2, sxth #4', 'add x0, x1, x2, uxtx #2', 'cmp sp, x1', 'cmp x1, w2, uxtw', 'cmp sp, #16', 'and sp, x1, #-16', 'adds x0, sp, #1', 'add w0, wsp, w1', 'add x0, x1, #4096', 'add x0, x1, #1, lsl #12', 'sub x0, x1, #-5', 'cmp x3, #-1', 'cmn w3, #4095', 'add x0, x1, #0xfff000', 'subs xzr, x1, #7', 'mov lr, x1', 'mov fp, sp']
    for v in ('0', '1', '0x1234', '65535', '65536', '-1', '-2', '-65536', '0xffff0000', '0x5555555555555555', '0xff00ff00ff00ff00', '0x1234000000000000', '0xffffffffffff1234', '7', '(1 << 4) + 3', '-0x80000000'): o.append(f'mov x5, #{v}')
    for v in ('0', '-1', '0xffffffff', '0x55555555', '0xffff1234', '0x7f0000', '65536'): o.append(f'mov w5, {v}')
    o += ['movz x0, #1', 'movz x0, #1, lsl #48', 'movk x0, #0xbeef, lsl #32', 'movk w0, #1, lsl #16', 'movn x0, #5', 'movn w1, #5, lsl #16']
    for a in ('and', 'ands', 'orr', 'eor'): o += [f'{a} x1, x2, #0xff', f'{a} w1, w2, #0x80000001', f'{a} x1, x2, #0x7ffffffffffffffe', f'{a} w3, w4, #-8']
    o += ['tst x1, #1', 'tst w1, #0xf0f0f0f0', 'bic x1, x2, #7']
    for a in ('lsl', 'lsr', 'asr', 'ror'): o += [f'{a} x1, x2, #0', f'{a} x1, x2, #63', f'{a} w1, w2, #9', f'{a} w1, w2, 31']
    for a in ('ubfx', 'sbfx', 'bfxil', 'ubfiz', 'sbfiz', 'bfi'): o += [f'{a} x1, x2, #3, #7', f'{a} w1, w2, #0, #32', f'{a} w1, w2, #16, #16', f'{a} x3, x4, #40, #24']
    o += ['uxtb w1, w2', 'uxth w1, w2', 'sxtb w1, w2', 'sxtb x1, w2', 'sxth x1, w2', 'sxth w1, w2', 'sxtw x1, w2']
    for c in 'eq ne hs lo mi pl vs vc hi ls ge lt gt le cs cc'.split(): o += [f'csel x0, x1, x2, {c}', f'cset w0, {c}', f'cinc w0, w1, {c}', f'ccmp x0, x1, #5, {c}', f'1: b.{c} 1b']
    o += ['csinc w0, w1, w2, al', 'csinv x0, xzr, x2, eq', 'csneg x0, x1, x2, lt', 'csetm x0, lt', 'cinv x0, x1, lt', 'cneg w0, w1, mi', 'ccmp w0, #31, #0, ne', 'ccmn x0, x2, #15, gt', 'fcsel d0, d1, d2, eq', 'fcsel s0, s1, s2, vc']
    P = ['[x1]', '[x1, #0]', '[sp, #8]', '[x1, #-8]', '[x1, #16]!', '[sp, -16]!', '[x1], #16', '[sp], 16', '[x1, x2]', '[x1, x2, lsl #0]', '[x1, w2, uxtw]', '[x1, w2, sxtw]', '[x1, x2, sxtx]', '[x1, #255]']
    for a, r, z in [('ldr', 'x0', 3), ('str', 'x0', 3), ('ldr', 'w0', 2), ('str', 'wzr', 2), ('ldrb', 'w0', 0), ('strb', 'w0', 0), ('ldrh', 'w0', 1), ('strh', 'w0', 1), ('ldrsb', 'w0', 0), ('ldrsb', 'x0', 0), ('ldrsh', 'w0', 1), ('ldrsh', 'x0', 1), ('ldrsw', 'x0', 2), ('ldr', 'q0', 4), ('str', 'q31', 4), ('ldr', 'd1', 3), ('str', 'd1', 3), ('ldr', 's1', 2), ('str', 's1', 2), ('ldr', 'h1', 1), ('str', 'b1', 0)]:
        o += [f'{a} {r}, {p}' for p in P] + [f'{a} {r}, [x3, #{(1 << z) * 100}]', f'{a} {r}, [x3, x4, lsl #{z}]', f'{a} {r}, [x3, w4, sxtw #{z}]']
        o += [f'{a.replace("ldr", "ldur").replace("str", "stur")} {r}, [x3, #{i}]' for i in (0, -9, 8, 255)]
    for r in ('x0, x1', 'w0, w1', 'q0, q1', 'd8, d9', 's2, s3'):
        for a in ('ldp', 'stp'): o += [f'{a} {r}, {p}' for p in ('[sp]', '[sp, #16]', '[x2, #-32]', '[sp, #-16]!', '[sp], #16', '[sp], 160')]
        o += [f'ldnp {r}, [x1]', f'stnp {r}, [x1, #16]']
    o += ['ldpsw x0, x1, [x2]', 'ldpsw x0, x1, [x2, #8]']
    for q in ('', 'b', 'h'):
        for r in (['x1', 'w1'] if not q else ['w1']):
            s = r.replace('1', '5')
            o += [f'{a}{q} {r}, [x9]' for a in ('ldxr', 'ldaxr', 'ldar', 'stlr', 'ldapr', 'ldlar', 'stllr')] + [f'{a}{q} w7, {r}, [sp]' for a in ('stxr', 'stlxr')]
            for k in ('', 'a', 'l', 'al'): o += [f'{a}{k}{q} {r}, {s}, [x3]' for a in ('cas', 'swp', 'ldadd', 'ldclr', 'ldeor', 'ldset', 'ldsmax', 'ldsmin', 'ldumax', 'ldumin')]
            for k in ('', 'l'): o += [f'{a}{k}{q} {r}, [x3]' for a in ('stadd', 'stclr', 'steor', 'stset', 'stsmax', 'stumin')]
    for k in ('', 'a', 'l', 'al'): o += [f'casp{k} x4, x5, x6, x7, [x0]', f'casp{k} w4, w5, w6, w7, [sp]', f'ldclrp{k} x1, x2, [x3]', f'ldsetp{k} x1, x2, [x3]', f'swpp{k} x1, x2, [x3]']
    for r in ('x1, x2', 'w1, w2'): o += [f'ldxp {r}, [x3]', f'ldaxp {r}, [x3]', f'stxp w9, {r}, [x3]', f'stlxp w9, {r}, [x3]', f'ldiapp {r}, [x3]', f'stilp {r}, [x3]']
    o += [f'crc32{c}{z} w1, w2, {"x" if z == "x" else "w"}3' for c in ('', 'c') for z in 'bhwx']
    o += ['1: cbz x1, 1b', '1: cbnz w1, 1b', '1: tbz x1, #63, 1b', '1: tbnz w1, 3, 1b', '1: b 1b', '1: bl 1b', '1: adr x1, 1b']
    for a in 'mov v1.16b, v2.16b;mov v1.8b, v2.8b;mov w1, v2.s[3];mov x1, v2.d[1];umov w1, v2.b[15];umov w1, v2.h[7];umov x1, v2.d[0];smov w1, v2.b[1];smov x1, v2.s[2];mov v1.s[2], w3;ins v1.d[1], x3;mov v1.b[7], w2;mov v1.d[1], v2.d[0];mov v1.b[3], v2.b[9];dup v1.16b, w2;dup v1.2d, x2;dup v1.4h, w2;dup v1.4s, v2.s[3];movi v1.16b, #255;movi v1.8b, 1;fmov d1, d2;fmov s1, s2;fmov d1, x2;fmov x1, d2;fmov s1, w2;fmov w1, s2;fjcvtzs w1, d2;cnt v1.8b, v2.8b;cnt v1.16b, v2.16b;addv b1, v2.16b;addv h1, v2.4h;addv s1, v2.4s;shrn v1.8b, v2.8h, #4;shrn2 v1.8h, v2.4s, #16;fcvt d1, s2;fcvt s1, d2;aese v1.16b, v2.16b;aesmc v1.16b, v2.16b;aesd v1.16b, v2.16b;aesimc v1.16b, v2.16b;fcmp d1, d2;fcmpe s1, s2;fmadd d0, d1, d2, d3;fmsub s0, s1, s2, s3;fnmadd d0, d1, d2, d3;fnmsub d0, d1, d2, d3'.split(';'): o.append(a)
    for a in 'fcvtzs fcvtzu fcvtns fcvtnu fcvtms fcvtmu fcvtps fcvtpu'.split(): o += [f'{a} x1, d2', f'{a} w1, d2', f'{a} x1, s2', f'{a} w1, s2']
    for a in ('scvtf', 'ucvtf'): o += [f'{a} d1, x2', f'{a} d1, w2', f'{a} s1, x2', f'{a} s1, w2']
    for a in 'fsqrt fabs fneg frintn frintp frintm frintz frinta frintx frinti'.split(): o += [f'{a} d1, d2', f'{a} s1, s2']
    for a in 'fadd fsub fmul fdiv fmax fmin fmaxnm fminnm fnmul'.split(): o += [f'{a} d1, d2, d3', f'{a} s1, s2, s3']
    for a in 'add sub cmeq cmgt cmge cmhi cmhs'.split(): o += [f'{a} v1.{t}, v2.{t}, v3.{t}' for t in '16b 8b 8h 4h 4s 2s 2d'.split()]
    for a in 'and orr eor bic orn bsl bit bif'.split(): o += [f'{a} v1.{t}, v2.{t}, v3.{t}' for t in ('16b', '8b')]
    return o
lines = arm()
d = tempfile.mkdtemp(); f = f'{d}/a.s'
target = 'aarch64-apple-darwin'
cc = ['clang', '-target', 'arm64-apple-macos11', '-march=armv8.7-a+lse128+rcpc3+crc+aes+sha3+rng+ssbs+predres+sb']
def clang(ls):
    """The bytes of each line; None for one that is refused."""
    open(f, 'w').write('.text\n' + ''.join(f'.globl m{i}\nm{i}:\n{l}\n' for i, l in enumerate(ls)))
    r = subprocess.run(cc + ['-c', f, '-o', f'{d}/a.o'], capture_output=True, text=True)
    if r.returncode:
        text = open(f).read().split('\n'); no = set()
        for m in re.finditer(r'a\.s:(\d+):\d+: error', r.stderr):
            i = int(m[1]) - 1
            while not re.fullmatch(r'm\d+:', text[i]): i -= 1
            no.add(int(text[i][1:-1]))
        assert no, r.stderr[:2000]
        ok = clang([l for i, l in enumerate(ls) if i not in no]); it = iter(ok)
        return [None if i in no else next(it) for i in range(len(ls))]
    s = subprocess.run(['objdump', '-s', '-j', '__text', f'{d}/a.o'], capture_output=True, text=True).stdout
    b = ''.join(''.join(m[1].split()) for m in re.finditer(r'^ [0-9a-f]+ ((?:[0-9a-f]+ ){1,4})', s, re.M))
    n = subprocess.run(['nm', '-n', f'{d}/a.o'], capture_output=True, text=True).stdout
    at = {int(m[2]): int(m[1], 16) for m in re.finditer(r'^([0-9a-f]+) T m(\d+)$', n, re.M)}
    base = min(at.values()); p = [at[i] - base for i in range(len(ls))] + [len(b) // 2]
    return [b[2 * p[i]:2 * p[i + 1]] for i in range(len(ls))]
theirs = clang(lines)
open(f'{d}/in', 'w').write('\n'.join(lines))
r = subprocess.run([exe, 'asm::tests::table', '--nocapture'], capture_output=True, text=True, env={**os.environ, 'ASM_IN': f'{d}/in', 'ASM_TARGET': target}).stdout
ours = [m[1] for m in re.finditer(r'= (.*?) \| ', r)]
assert len(ours) == len(lines), (len(ours), len(lines), r[-500:])
bad = 0
for l, a, b in zip(lines, theirs, ours):
    if a is None and b.startswith('error'): continue
    if a != b: bad += 1; print(f'{l:40} clang {a} ours {b[:90]}')
print(len(lines), 'lines,', sum(a is None for a in theirs), 'refused by clang,', bad, 'differ')
