#!/usr/bin/env python3
"""asmtest.py arm64|x86-64 CARGO-TEST-BINARY [FILE]: our assembler (core/src/asm*.rs) against the system's (clang), line by line, over many
operands, or for the lines of FILE. SEED: another choice of operands."""
import sys, subprocess, re, tempfile, os, itertools, random
random.seed(int(os.environ.get("SEED", "1"))); arch, exe = sys.argv[1], sys.argv[2]
def arm():
    o = []
    X, W = ['x0', 'x7', 'x30', 'xzr'], ['w0', 'w9', 'w30', 'wzr']
    def rr(names, n, more=('',), sets=(X, W)):
        for a in names:
            for s in sets:
                for m in more: o.append(f'{a} ' + ', '.join(random.choice(s) for _ in range(n)) + m)
    o += 'nop;yield;wfe;wfi;sev;sevl;csdb;clrex;eret;paciasp;autiasp;pacibsp;autibsp;xpaclri;bti;bti c;bti j;bti jc;hint #0;hint #20;hint #34;isb;isb sy;isb #3;ret;ret x3;br x4;blr x30;svc #0;svc 0x80;svc #99;brk #1;brk 0xf003;hlt #5;udf #16;udf #0;hvc #1;smc #2;sb'.split(';')
    o += [f'{a} {b}' for a in ('dmb', 'dsb') for b in 'sy st ld ish ishst ishld nsh nshst nshld osh oshst oshld #5'.split()]
    o += [f'mrs x3, {r}' for r in 'nzcv daif fpcr fpsr tpidr_el0 tpidrro_el0 tpidr_el1 cntfrq_el0 cntpct_el0 cntvct_el0 ctr_el0 dczid_el0 midr_el1 mpidr_el1 revidr_el1 currentel sctlr_el1 pmccntr_el0 dit ssbs rndr rndrrs id_aa64pfr0_el1 id_aa64pfr1_el1 id_aa64dfr0_el1 id_aa64isar0_el1 id_aa64isar1_el1 id_aa64isar2_el1 id_aa64mmfr0_el1 id_aa64mmfr1_el1 id_aa64mmfr2_el1 S3_3_C13_C0_2 s3_0_c4_c2_2'.split()]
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
    for a in 'mvn v3.16b, v3.16b;not v1.8b, v2.8b;neg v1.4s, v2.4s;abs v1.2d, v2.2d;neg v1.8b, v2.8b;abs v3.4h, v9.4h;mov v1.16b, v2.16b;mov v1.8b, v2.8b;mov w1, v2.s[3];mov x1, v2.d[1];umov w1, v2.b[15];umov w1, v2.h[7];umov x1, v2.d[0];smov w1, v2.b[1];smov x1, v2.s[2];mov v1.s[2], w3;ins v1.d[1], x3;mov v1.b[7], w2;mov v1.d[1], v2.d[0];mov v1.b[3], v2.b[9];dup v1.16b, w2;dup v1.2d, x2;dup v1.4h, w2;dup v1.4s, v2.s[3];movi v1.16b, #255;movi v1.8b, 1;fmov d1, d2;fmov s1, s2;fmov d1, x2;fmov x1, d2;fmov s1, w2;fmov w1, s2;fjcvtzs w1, d2;cnt v1.8b, v2.8b;cnt v1.16b, v2.16b;addv b1, v2.16b;addv h1, v2.4h;addv s1, v2.4s;shrn v1.8b, v2.8h, #4;shrn2 v1.8h, v2.4s, #16;fcvt d1, s2;fcvt s1, d2;aese v1.16b, v2.16b;aesmc v1.16b, v2.16b;aesd v1.16b, v2.16b;aesimc v1.16b, v2.16b;fcmp d1, d2;fcmpe s1, s2;fmadd d0, d1, d2, d3;fmsub s0, s1, s2, s3;fnmadd d0, d1, d2, d3;fnmsub d0, d1, d2, d3'.split(';'): o.append(a)
    for a in 'fcvtzs fcvtzu fcvtns fcvtnu fcvtms fcvtmu fcvtps fcvtpu'.split(): o += [f'{a} x1, d2', f'{a} w1, d2', f'{a} x1, s2', f'{a} w1, s2']
    for a in ('scvtf', 'ucvtf'): o += [f'{a} d1, x2', f'{a} d1, w2', f'{a} s1, x2', f'{a} s1, w2']
    for a in 'fsqrt fabs fneg frintn frintp frintm frintz frinta frintx frinti'.split(): o += [f'{a} d1, d2', f'{a} s1, s2']
    for a in 'fadd fsub fmul fdiv fmax fmin fmaxnm fminnm fnmul'.split(): o += [f'{a} d1, d2, d3', f'{a} s1, s2, s3']
    for a in 'add sub cmeq cmgt cmge cmhi cmhs'.split(): o += [f'{a} v1.{t}, v2.{t}, v3.{t}' for t in '16b 8b 8h 4h 4s 2s 2d'.split()]
    for a in 'and orr eor bic orn bsl bit bif'.split(): o += [f'{a} v1.{t}, v2.{t}, v3.{t}' for t in ('16b', '8b')]
    return o
def x86():
    o = 'nop;pause;cpuid;syscall;sysretq;rdtsc;rdtscp;xgetbv;xsetbv;mfence;lfence;sfence;ud2;int3;hlt;cli;sti;clc;stc;cmc;cld;std;ret;leave;pushfq;popfq;iretq;wrmsr;rdmsr;rdpmc;wbinvd;swapgs;clts;endbr64;emms;vzeroupper;vzeroall;cbw;cwde;cdqe;cwd;cdq;cqo;lahf;sahf;fninit;fld1;fldz;xend;xtest;serialize;monitor;mwait;rdpkru;wrpkru;vmcall;vmmcall;movsb;movsw;movsq;stosb;stosw;stosd;stosq;cmpsb;cmpsq;scasb;scasd;lodsb;lodsd;lodsq;rep movsb;rep stosq;repe cmpsb;repne scasb;rep movsb [rdi], [rsi];rep stosb'.split(';')
    R = {8: ['rax', 'rcx', 'rbx', 'rsp', 'rbp', 'rsi', 'rdi', 'r8', 'r12', 'r13', 'r15'], 4: ['eax', 'ecx', 'ebx', 'edi', 'r9d', 'r13d'], 2: ['ax', 'dx', 'bp', 'r10w'], 1: ['al', 'cl', 'bl', 'ah', 'dh']}
    B = ['al', 'bl', 'sil', 'dil', 'r11b']
    P = {8: 'qword ptr ', 4: 'dword ptr ', 2: 'word ptr ', 1: 'byte ptr '}
    M = ['[rax]', '[rsp]', '[rbp]', '[r12]', '[r13]', '[rcx + 8]', '[rsp + 0x10]', '[r12 - 16]', '[rax + rbx]', '[rax + rcx*4 + 100]', '[rbp + r13*8 - 1000]', '[r15 + r9*2]', '[rdi*8 + 5]', '[rbx + rsp]', '[rdx + 128]', '[rdx - 128]', '[r8 + 4*r9 + 8]', '[rsi + 2*8]']
    for a in 'add or adc sbb and sub xor cmp mov test xchg'.split():
        for z, l in R.items():
            for _ in range(4): o.append(f'{a} {random.choice(l)}, {random.choice(l)}')
            m = random.choice(M); o += [f'{a} {random.choice(l[:3])}, {m}', f'{a} {m}, {random.choice(l[:3])}', f'{a} {P[z]}{random.choice(M)}, {l[-1] if z > 1 else "cl"}']
            if a != 'xchg':
                for v in ('0', '1', '-1', '127', '128', '-128', '0x1000', '0x7fffffff', '0xffffffff', '-0x80000000', '0x10000'):
                    # clang cuts off what does not fit.
                    if z < 4 and int(v, 0) >> (8 * z) not in (0, -1): continue
                    o += [f'{a} {l[0]}, {v}', f'{a} {l[1]}, {v}', f'{a} {P[z]}{random.choice(M)}, {v}']
        o += [f'{a} {random.choice(B)}, {random.choice(B)}' for _ in range(4)]
    o += ['mov rax, 0x123456789abcdef0', 'mov r9, 0xffffffff', 'mov r9, 0x80000000', 'movabs rcx, 5', 'mov rcx, -5', 'mov [rax], cl', 'mov ax, ds', 'mov eax, cs', 'mov rax, fs', 'mov ds, ax', 'mov ss, eax', 'mov rax, cr0', 'mov cr3, rdi', 'mov rax, cr2', 'mov dr7, rax', 'mov rcx, dr0', 'mov r8, cr4', 'xchg eax, eax', 'xchg r8, rax', 'xchg rax, r8', 'xchg ecx, eax', 'xchg rbx, rsi']
    for a in 'rol ror rcl rcr shl shr sal sar'.split(): o += [f'{a} {r}, {c}' for r in ('rax', 'r9d', 'cx', 'bl', 'dil') for c in ('1', '5', 'cl')] + [f'{a} qword ptr [rax], 3', f'{a} r8']
    for a in 'not neg mul imul div idiv inc dec'.split(): o += [f'{a} {r}' for r in ('rax', 'r9', 'ecx', 'si', 'bl', 'r9b', 'sil', 'qword ptr [rax + 8]', 'byte ptr [r9]')]
    C = 'o no b c nae ae nb nc e z ne nz be na a nbe s ns p pe np po l nge ge nl le ng g nle'.split()
    for c in C: o += [f'set{c} al', f'set{c} r9b', f'cmov{c} rax, r9', f'1: j{c} 1b']
    o += ['setne sil', 'setc byte ptr [rax]', 'cmovb eax, dword ptr [rax]', 'cmovne r9w, ax']
    for a in 'bt bts btr btc'.split(): o += [f'{a} rax, rcx', f'{a} r9d, 5', f'{a} qword ptr [rax], 6', f'{a} dword ptr [rdi], esi', f'lock {a} dword ptr [rdi], esi']
    for a in 'bsf bsr tzcnt lzcnt popcnt'.split(): o += [f'{a} rax, rcx', f'{a} r9d, r10d', f'{a} ax, cx', f'{a} rax, [r9]']
    o += [f'{a} rax, {r}' for a in ('movzx', 'movsx') for r in ('cl', 'r9b', 'sil', 'cx', 'byte ptr [rax]', 'word ptr [r8]')] + ['movzx eax, sil', 'movzx r9w, al', 'movsx ecx, dx', 'movsxd rax, ecx', 'movsxd r9, dword ptr [rax]']
    o += [f'lea {r}, {m}' for r in ('rax', 'r9d') for m in M] + ['1: lea rax, [rip + 1b]', '1: lea r9, [1b + rip]', '1: mov eax, [rip + 1b]', '1: cmp dword ptr [rip + 1b], 5']
    o += 'imul rax, rcx;imul r9d, [rax];imul rax, rcx, 5;imul rax, rcx, 500;imul ax, cx, 500;cmpxchg [rdi], rsi;lock cmpxchg [rdi], esi;lock cmpxchg qword ptr [r9], r10;lock xadd [rax], ecx;xadd al, bl;lock cmpxchg8b qword ptr [rdi];cmpxchg16b xmmword ptr [rdi];lock cmpxchg16b xmmword ptr [r9 + 16];lock inc dword ptr [rax];lock or dword ptr [rsp], 0;lock add qword ptr [rsp - 8], 0;push rax;push r9;pop rbx;pop r15;push 5;push 500;push qword ptr [rax];push [r9];pop qword ptr [rsp + 8];call rax;call r9;jmp r11;jmp qword ptr [rax];call [rsp + 8];jmp [r9*8 + 8];ret 8;int 0x80;int 3;xabort 5;bswap eax;bswap r9;bswap rcx;shld rax, rcx, 5;shrd eax, ecx, cl;shrd [r9], rcx, 9;rdrand rax;rdrand r9d;rdseed ecx;rdrand ax;adcx rax, r9;adox ecx, [rax];crc32 eax, cl;crc32 rax, r9;crc32 eax, ecx;crc32 eax, cx;crc32 rax, byte ptr [r9];crc32 r9d, sil'.split(';')
    for n in 'vfmadd', 'vfmsub', 'vfnmadd', 'vfnmsub':
        for x in '132', '213', '231': o += f'{n}{x}sd xmm1, xmm9, xmm12;{n}{x}ss xmm9, xmm2, dword ptr [rax + 4];{n}{x}sd xmm3, xmm4, qword ptr [r9];{n}{x}pd ymm1, ymm12, ymm3;{n}{x}ps xmm9, xmm2, [rcx];{n}{x}ps ymm9, ymm2, ymmword ptr [rcx]'.split(';')
        o += f'{n}sd xmm1, xmm9, xmm12, xmm3;{n}ss xmm9, xmm2, xmm3, xmm12;{n}ss xmm9, xmm2, dword ptr [rax + 4], xmm9;{n}sd xmm3, xmm4, xmm5, qword ptr [r9];{n}pd ymm1, ymm12, ymm3, ymm9;{n}ps xmm9, xmm2, xmm3, [rcx];{n}ps ymm9, ymm2, ymmword ptr [rcx], ymm4'.split(';')
    o += 'mulx rax, rcx, r9;mulx r9d, ecx, [rax];pdep rax, rcx, rdx;pext eax, r9d, edx;andn rax, r9, rcx;shlx rax, r9, rcx;shrx eax, [r9], ecx;sarx rax, rcx, r9;bzhi rax, rcx, rdx;bextr eax, ecx, edx;rorx rax, r9, 5;rorx eax, [rcx], 7;ldmxcsr [rsp];stmxcsr dword ptr [rax + 4];clflush [rax];clflushopt [r9];clwb [rax];fxsave64 [rax];fxrstor64 [r9];fxsave [rdi];xsave64 [rax];xrstor64 [rcx];prefetcht0 [rax];prefetcht1 [rax];prefetcht2 [r9];prefetchnta [rax + 64];prefetchw [rax];invlpg [rax];lgdt [rax];lidt [r9];sgdt [rax];sidt [rax];ltr ax;lldt cx;rdfsbase rax;wrfsbase r9;rdgsbase eax;wrgsbase rcx;fldcw [rax];fnstcw word ptr [r9];fstcw [rax];fnstsw ax;fstsw ax;fld dword ptr [rax];fld qword ptr [r9];fstp qword ptr [rax];fst dword ptr [rax];fstp st(0);fld st(1);ffree st(7);in al, dx;in ax, dx;in eax, dx;in al, 0x60;out dx, al;out dx, eax;out 0x80, al;out dx, ax;out 5, eax'.split(';')
    o += 'movd xmm0, eax;movd xmm9, r9d;movd ecx, xmm3;movd dword ptr [rax], xmm1;movq xmm0, rax;movq r9, xmm12;movq xmm1, xmm9;movq xmm1, qword ptr [rax];movq [r9], xmm3;movss xmm0, xmm1;movsd xmm9, [rax];movsd [rax], xmm1;movss dword ptr [r9], xmm9;pmovmskb eax, xmm3;pmovmskb r9d, xmm12;vpmovmskb eax, xmm3;vpmovmskb r9d, ymm3;vpmovmskb eax, ymm12;cvtsi2sd xmm0, eax;cvtsi2sd xmm9, r9;cvtsi2ss xmm1, dword ptr [rax];cvtsi2ss xmm1, qword ptr [rax];cvtsd2si rax, xmm0;cvttsd2si eax, xmm9;cvttss2si r9, xmm1;cvtss2si eax, [rax];pshufd xmm0, xmm1, 0x4e;pshufd xmm9, [rax], 5'.split(';')
    for a in 'movaps movups movapd movupd movdqa movdqu sqrtsd sqrtss sqrtpd sqrtps addsd addss subsd subss mulsd mulss divsd divss ucomisd ucomiss cvtss2sd cvtsd2ss cvtps2pd cvtpd2ps addps addpd mulps mulpd xorps xorpd andps andpd orps pxor pand por pandn paddb paddw paddd paddq psubb psubd psubq pcmpeqb pcmpeqw pcmpeqd pcmpgtb pminub pmaxub punpcklqdq punpckhqdq pshufb aesenc aesenclast aesdec aesdeclast aesimc ptest'.split(): o += [f'{a} xmm1, xmm2', f'{a} xmm9, xmm12', f'{a} xmm9, [rax + 8]', f'{a} xmm1, [r9]']
    for a in 'movntps movntpd movntdq'.split(): o += [f'{a} [rax], xmm9', f'{a} xmmword ptr [r9 + 8*r10], xmm1', f'v{a} [rax], xmm9', f'v{a} ymmword ptr [r9], ymm1']
    o += ['movntdqa xmm9, [rax]', 'movntdqa xmm1, xmmword ptr [r9 + 4]', 'vmovntdqa xmm9, [rax]', 'vmovntdqa ymm1, [r9]', 'movntss [rax], xmm9', 'movntsd [r9], xmm1', 'movnti [rax], r9d', 'movnti [r9 + 5], rax', 'movnti dword ptr [r9], eax']
    for a in 'movaps movups movapd movupd movdqa movdqu'.split(): o += [f'{a} [rax], xmm9', f'{a} xmmword ptr [r9 + r10], xmm1', f'v{a} xmmword ptr [rax], xmm1', f'v{a} xmm1, xmm9', f'v{a} ymm9, [rax]', f'v{a} ymmword ptr [r9], ymm1']
    for a in 'addps addpd mulps xorps andpd orps pxor pand por pandn paddb paddq psubb pcmpeqb pminub pshufb aesenc aesdeclast'.split(): o += [f'v{a} xmm1, xmm2, xmm3', f'v{a} xmm9, xmm10, [rax]', f'v{a} xmm1, xmm2, xmm12'] + ([] if 'aes' in a else [f'v{a} ymm1, ymm2, ymm3', f'v{a} ymm12, ymm1, [r9 + 32]'])
    for a in 'addsd subss mulsd divss'.split(): o += [f'v{a} xmm1, xmm2, xmm3', f'v{a} xmm1, xmm9, [rax]']
    o += ['1: jmp 1b', '1: call 1b', '1: jmp 2f; nop; 2:', '1: call 2f; nop; 2: ret', 'je 2f; ' + 'nop; ' * 127 + '2:', 'je 2f; ' + 'nop; ' * 128 + '2:', '1: ' + 'nop; ' * 126 + 'jmp 1b', '1: ' + 'nop; ' * 127 + 'jmp 1b', 'mov {rax}, 1', 'cmp al, 5; sete al', '1: lock cmpxchg [rip + 1b], ecx']
    return o
MASKS = ["", "", "", " {k3}", " {k7}{z}"]
PLACES = ["[rax]", "[r9 + 64]", "[rbp + r13*8 + 32]", "[rsp + 4]", "[rdx - 128]", "[r12 + 8*r10 + 100]", "[rbx + 8192]", "[r13]"]
COPIES = ["", "", "", "", "", "", " {1to2}", " {1to4}", " {1to8}", " {1to16}"]
SIZES = ["", "", "", "", "", "", "dword ptr ", "qword ptr ", "xmmword ptr ", "ymmword ptr ", "zmmword ptr "]


def vector(kinds=("xmm", "ymm", "zmm")):
    return random.choice(kinds) + random.choice(["0", "3", "9", "15", "17", "30"])


def memory():
    return random.choice(SIZES) + random.choice(PLACES) + random.choice(COPIES)


def avx_line(name):
    """`name` with some operands: most lines fit together, clang decides about the others."""
    kinds = (random.choice(["xmm", "ymm", "zmm"]),) if random.random() < 0.9 else ("xmm", "ymm", "zmm")
    others = kinds if random.random() < 0.7 else ("xmm", "ymm")
    last = memory() if random.random() < 0.5 else vector(others)
    first = vector(kinds) + random.choice(MASKS)
    # With a constant the names of others have a rounding, which we do not know.
    shapes = [[first, last], [first, vector(kinds), last]]
    if re.search("shu|perm|blend|insert|tern", name):
        shapes = [[first, last, "5"], [first, vector(kinds), last], [first, vector(kinds), last, "0x12"]]
    if "extract" in name:
        shapes = [[last + random.choice(MASKS), vector(kinds), "1"]]
    elif "mov" in name:
        shapes = [[first, last], [memory() + random.choice(MASKS), vector(kinds)], [first, vector(kinds), last]]
    return f"{name} " + ", ".join(random.choice(shapes))


def avx():
    """Every row of the table in core/src/asm_avx.rs, those with other names, and the instructions with masks."""
    source = open(f"{os.path.dirname(os.path.abspath(__file__))}/../core/src/asm_avx.rs").read()
    names = sorted(set(re.findall(r'^    \("(v\w+)", ', source, re.M)))
    names += [f"vfm{kind}{order}{end}" for kind in ("add", "sub", "addsub", "subadd") for order in (132, 213, 231) for end in ("ps", "pd", "ss", "sd")]
    names += [f"vfnm{kind}{order}{end}" for kind in ("add", "sub") for order in (132, 213, 231) for end in ("ps", "pd", "ss", "sd")]
    names += [f"v{name}" for name in "addps addpd mulps mulpd xorps xorpd andps andpd orps addsd subss mulsd divss sqrtsd sqrtss cvtss2sd cvtsd2ss".split()]
    names += [f"vp{name}" for name in "xor and or andn addb addw addd addq subb subd subq cmpeqd cmpgtb minub maxub unpcklqdq unpckhqdq shufb".split()]
    lines = [avx_line(name) for name in names for _ in range(60)]
    for size, register in zip("bwdq", ["ecx", "r9d", "r13d", "r9"]):
        lines += [f"kmov{size} {a}, {b}" for a, b in [("k1", "k2"), ("k3", register), (register, "k7"), ("k1", "rcx"), ("k1", "ecx"), ("k1", "cl")]]
        lines += [f"kmov{size} {a}" for place in PLACES for a in (f"k5, {place}", f"{place}, k5", f"k5, word ptr {place}")]
        lines += [f"{name}{size} k1, k0, k7" for name in ("kand", "kandn", "kor", "kxnor", "kxor", "kadd")]
        lines += [f"{name}{size} k1, k7" for name in ("knot", "kortest", "ktest")]
        lines += [f"{name}{size} k1, k7, {by}" for name in ("kshiftl", "kshiftr") for by in (1, 0, 255)]
    lines += ["vpinsrd xmm1, xmm9, [rax + 8], 2", "vpinsrd xmm1, xmm9, r9d, 1", "vpinsrq xmm1, xmm9, rcx, 1", "vpinsrq xmm12, xmm9, [r9], 0"]
    lines += ["1: vmovups zmm1, [rip + 1b]", "1: vaddps zmm1, zmm2, dword ptr [rip + 1b] {1to16}", "1: vpermilps zmm1, [rip + 1b], 5", "1: kmovw k1, [rip + 1b]"]
    return lines


arm64 = arch == 'arm64'
lines = arm() if arm64 else x86() + avx()
if len(sys.argv) > 3:
    lines = open(sys.argv[3]).read().splitlines()
d = tempfile.mkdtemp(); f = f'{d}/a.s'
target = 'aarch64-apple-darwin' if arm64 else 'x86_64-unknown-linux-gnu'
cc = ['clang', '-target', 'arm64-apple-macos11', '-march=armv8.7-a+lse128+rcpc3+crc+aes+sha3+rng+ssbs+predres+sb'] if arm64 else ['clang', '-target', 'x86_64-apple-macos11', '-march=sapphirerapids']
head = '' if arm64 else '.intel_syntax noprefix\n'
def clang(ls):
    """The bytes of each line; None for one that is refused."""
    open(f, 'w').write(head + '.text\n' + ''.join(f'.globl m{i}\nm{i}:\n{l if arm64 else l.replace("; ", chr(10))}\n' for i, l in enumerate(ls)))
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
    # clang swaps the operands of some instructions if that makes them shorter.
    if a and a.startswith('c5') and b.startswith('c4') and len(a) == len(b) - 2: continue
    if a != b: bad += 1; print(f'{l:40} clang {a} ours {b[:90]}')
print(len(lines), 'lines,', sum(a is None for a in theirs), 'refused by clang,', bad, 'differ')
