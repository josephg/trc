#!/usr/bin/env python3
"""neontest.py [-x [--avx512]|-w] [--seed S] OUTDIR [N] [REGEX]: programs that call each stable fn of core::arch::aarch64, with -x of x86_64 up to AVX2 (those of AVX-512 instead with --avx512), with -w of wasm32, with some operands and print a hash of what it gives, N fns (300) in each. With a seed, one program with N of them that it chooses, and operands from it.

rustc compiles them as they are (RUSTC_BOOTSTRAP=1), derust with `--std real`.
"""
import re, sys, os, subprocess, zlib, random
import rustversion  # rustc of the version that we follow
RAND = int(sys.argv.pop(sys.argv.index('--seed') + 1)) if '--seed' in sys.argv else None
if RAND is not None: sys.argv.remove('--seed')
X86 = sys.argv[1] == '-x' and sys.argv.pop(1)
AVX512 = '--avx512' in sys.argv
if AVX512: sys.argv.remove('--avx512')
WASM = sys.argv[1] == '-w' and sys.argv.pop(1)
out, per, want = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 300, re.compile(sys.argv[3] if len(sys.argv) > 3 else '')
CORE = subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip() + '/lib/rustlib/src/rust/library/stdarch/crates/core_arch/src'
I8MM = X86 or sys.platform != 'darwin' or subprocess.run(['sysctl', '-n', 'hw.optional.arm.FEAT_I8MM'], capture_output=True, text=True).stdout.strip() != '0'
VEC = re.compile(r'(__m)(128|256|512)[id]?$' if X86 else r'(v)(128)$' if WASM else r'(?:int|uint|poly|float)(\d+)x(\d+)(?:x(\d))?_t$')
NUM = {'i8', 'i16', 'i32', 'i64', 'u8', 'u16', 'u32', 'u64', 'f32', 'f64', 'p8', 'p16', 'p64', 'p128'}
OK = {'neon', 'aes', 'sha2', 'sha3', 'crc', 'dotprod', 'i8mm', 'rdm', 'fcma', 'frintts', 'jsconv', 'v8', 'crypto', 'fp-armv8', 'v7', 'fp16', 'fhm'}
ARM = not X86 and not WASM
if ARM: NUM.add('f16')
if WASM: OK = {'simd128', 'relaxed-simd'}
if X86: OK = set('sse sse2 sse3 ssse3 sse4.1 sse4.2 avx avx2 fma aes pclmulqdq sha bmi1 bmi2 adx lzcnt popcnt'.split())
if AVX512:
    # Those of the processor that the tests run on.
    OK |= set('avx512f avx512dq avx512ifma avx512cd avx512bw avx512vl avx512vbmi avx512vbmi2 avx512vnni avx512bitalg avx512vpopcntdq gfni vaes vpclmulqdq'.split())
    NUM |= {f'__mmask{n}' for n in (8, 16, 32, 64)}
# Those that ask the processor, jump, or read where a random number says.
NOT = re.compile('gather|scatter|csr|_undefined|_MM_|rdtsc|rdrand|rdseed|xsave|xgetbv|fxsave|cpuid|_bittest|broadcast_[ps][sd]$')
XF = [f'{d}/{f}.rs' for d, l in (('x86', 'sse sse2 sse3 ssse3 sse41 sse42 avx avx2 fma aes pclmulqdq sha bmi1 bmi2 adx abm'), ('x86_64', 'sse sse2 sse41 sse42 avx bmi bmi2 adx abm')) for f in l.split()]
if AVX512:
    XF = [f'x86/{f}.rs' for f in 'avx512f avx512dq avx512ifma avx512cd avx512bw avx512vbmi avx512vbmi2 avx512vnni avx512bitalg avx512vpopcntdq gfni vaes vpclmulqdq'.split()]
    XF += [f'x86_64/{f}.rs' for f in 'avx512f avx512bw'.split()]
calls = {}
for f in XF if X86 else ('wasm32/simd128.rs', 'wasm32/relaxed_simd.rs') if WASM else ('arm_shared/neon/generated.rs', 'arm_shared/neon/mod.rs', 'aarch64/neon/generated.rs', 'aarch64/neon/mod.rs', 'arm_shared/crc.rs', 'aarch64/crc.rs', 'arm_shared/crypto.rs'):
    if not os.path.exists(f'{CORE}/{f}'): continue
    t = open(f'{CORE}/{f}').read()
    for m in re.finditer(r'((?:^#\[(?:[^\n]|\n(?!\n|pub|#\[))*\n)+)pub (?:const )?(?:unsafe )?fn (\w+)(<[^>]*>)?\s*\(([^)]*)\)\s*(?:->\s*([^\s{]+)\s*)?\{(.*?)^\}', t, re.M | re.S):
        at, name, gen, args, ret, body = m.groups()
        if re.search('mmla|sudot|usdot', name) and not I8MM or not want.search(name) or 'cfg(target_arch = "arm")' in at and 'not(' not in at: continue
        if re.search(r'\bunstable\(\s*feature', at): continue
        if 'unstable(feature' in re.sub(r'rustc_const_unstable\(feature|target_arch = "arm",\s*unstable|cfg_attr\(\s*target_arch = "arm".*?unstable', '', at, flags=re.S): continue
        if 'target_endian = "big"' in at and 'not(target_endian' not in at: continue
        fs = {x for y in re.findall(r'target_feature\(enable = "([^"]*)"', at) for x in y.split(',')}
        if not fs <= OK or X86 and (NOT.search(name) or 'stable(' not in at): continue
        gen = re.sub(r'\s+', ' ', gen or '')
        if X86: args = args.replace('&mut ', '*mut ')
        ps = [x.split(':', 1)[1].strip() for x in re.split(r',\s*', args.strip()) if ':' in x]
        ret = ret or '()'
        types = ps + [ret]
        if any(not (VEC.match(p.split(' ')[-1]) or p.split(' ')[-1] in NUM or p == '()' or p.startswith('*')) for p in types): continue
        cs = [[]]
        for g in re.findall(r'const (\w+)\s*:', gen or ''):
            lo, hi = 0, 0
            if 'static_assert_round_mode' in body: cs = [c + [v] for c in cs for v in range(5)]; continue
            elif 'static_assert_extended_rounding' in body: cs = [c + [v] for c in cs for v in (0, 2, 4, 8, 11)]; continue
            elif r := re.search(rf'static_assert!\(\s*{g} >= (-?\d+) && {g} <= (-?\d+)', body): lo, hi = int(r[1]), int(r[2])
            elif r := re.search(rf'static_assert!\(\s*{g} == (\d+)(?: \|\| {g} == (\d+))*', body): lo, hi = int(r[1]), int(r[1])
            elif r := re.search(rf'static_assert_uimm_bits!\(\s*{g}, (\d+)', body): lo, hi = 0, (1 << int(r[1])) - 1
            elif 'static_assert_sae' in body and g == 'SAE': cs = [c + [v] for c in cs for v in (4, 8)]; continue
            elif 'static_assert_mantissas_sae' in body and g == 'SAE': cs = [c + [v] for c in cs for v in (4, 8, 12)]; continue
            elif (g == 'ROUNDING' and AVX512 or 'static_assert_rounding' in body) and (g == 'ROUNDING' or not AVX512): cs = [c + [v] for c in cs for v in (4 * AVX512, 8, 9, 10, 11)]; continue
            elif r := WASM and re.search(rf'static_assert!\(\s*{g} < (\d+)', body): lo, hi = 0, int(r[1]) - 1
            elif WASM: lo, hi = 0, (int(m[1]) if (m := re.search(r'x(\d+)_', name)) else 128 // int(re.search(r'(?:load|store)(\d+)', name)[1])) - 1
            elif AVX512 and re.search(r'IMM|COUNT|MASK', g): lo, hi = 0, 255
            elif 'static_assert' in body and g in body or X86: print('?', name); continue
            # Some of their own checks allow too much.
            if not X86 and 'LANE' in g or 'IMM5' in g and 'get' in name: hi = min(hi, max(int(VEC.match(p)[2]) for p in ps if VEC.match(p)) - 1)
            if re.match('vcvt.*32', name) and '64' not in name: hi = min(hi, 32)
            if WASM and 'shuffle' in name: cs = [c + [zlib.crc32(f'{name}{g}{i}'.encode()) % (hi + 1)] for i, c in enumerate(cs * (4 if len(cs) == 1 else 1))]; continue
            cs = [c + [v] for c in cs for v in sorted({lo, hi, (lo + hi) // 2} | ({hi // 3, 14, 5, 6, 200} & set(range(hi)) if X86 else set()))]
        calls[name] = (ps, ret, cs[:9], fs)
HEAD = '''#![allow(warnings)]
#![feature(stdarch_neon_dotprod, stdarch_neon_i8mm, stdarch_neon_sha3, stdarch_neon_fcma, stdarch_neon_ftts, f16)]
use core::arch::aarch64::*;
#[link(name = "System")]
extern "C" { fn abort() -> !; fn printf(f: *const u8, ...) -> i32; fn fflush(f: *mut u8) -> i32; }
type p128 = u128; type p64 = u64; type p16 = u16; type p8 = u8;
static mut SEED: u64 = 1;
fn next() -> u64 { unsafe { SEED = SEED.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); let x = SEED; (x ^ x >> 29).wrapping_mul(0x9E3779B97F4A7C15) >> 7 } }
/// How: 0 any bits, small numbers, or those at the ends; 2, 4, 8: floats.
fn fill(p: *mut u8, n: usize, how: usize) {
    let mut i = 0;
    let m = next() % 4;
    while i < n { unsafe {
        let r = next();
        if how == 4 { let v = [r as i32 as f32 / 65536.0, (r % 9) as f32 - 4.5, f32::from_bits(r as u32 & 0xbfff_ffff), (r as i16) as f32 / 8.0][m as usize]; (p.add(i) as *mut f32).write_unaligned(v); i += 4; }
        else if how == 2 { let v = [r as u16 & 0xbfff, [0, 0x3c00, 0x4000, 0x4200, 0x4400, 0xbc00, 0xc000, 0x3800, 0x4500][(r % 9) as usize], r as u16 & 0x83ff | ((r >> 20) as u16 % 10 + 10) << 10, 0x3c00 | r as u16 & 0x83ff][m as usize]; (p.add(i) as *mut u16).write_unaligned(v); i += 2; }
        else if how == 8 { let v = [r as i64 as f64 / 65536.0, (r % 9) as f64 - 4.5, f64::from_bits(r & 0xbfff_ffff_ffff_ffff), (r as i16) as f64 / 8.0][m as usize]; (p.add(i) as *mut f64).write_unaligned(v); i += 8; }
        else { *p.add(i) = [r as u8, r as u8, (r % 20) as u8, [0x7f, 0x80, 0xff, 0, 1][(r % 5) as usize]][m as usize]; i += 1; }
    } }
}
fn val<T>(how: usize) -> T { let mut x = core::mem::MaybeUninit::<T>::uninit(); fill(x.as_mut_ptr() as *mut u8, size_of::<T>(), how); unsafe { x.assume_init() } }
#[repr(C, align(64))]
struct Buf([u8; 128]);
struct H(u64);
impl H { fn add<T>(&mut self, x: T) { let p = &x as *const T as *const u8; for i in 0..size_of::<T>() { self.0 = (self.0 ^ unsafe { *p.add(i) } as u64).wrapping_mul(0x100000001b3); } } }
fn main() { run(); }
'''
if X86: HEAD = HEAD.replace('aarch64', 'x86_64').replace('name = "System"', 'name = "c"'); HEAD = re.sub(r'#!\[feature.*\n', '', HEAD)
if WASM:
    HEAD = HEAD.replace('aarch64', 'wasm32'); HEAD = re.sub(r'#!\[feature.*\n', '', HEAD)
    HEAD = re.sub(r'#\[link\(.*\n.*\n', '''#[link(wasm_import_module = "wasi_snapshot_preview1")]
unsafe extern "C" { fn fd_write(fd: i32, v: *const [usize; 2], n: usize, done: *mut usize) -> i32; }
fn say(s: &str, mut n: u64) {
    let mut h = [10u8; 18]; h[0] = b' '; for i in 0..16 { h[16 - i] = b"0123456789abcdef"[(n & 15) as usize]; n >>= 4; }
    for l in [s.as_bytes(), &h] { let v = [l.as_ptr() as usize, l.len()]; let mut n = 0; unsafe { fd_write(1, &v, 1, &mut n); } }
}
''', HEAD)
os.makedirs(out)
names = sorted(calls)
if RAND is not None: names = sorted(random.Random(RAND).sample(names, min(per, len(names))))
def how(t, n=''):
    if WASM and t == 'v128': t = (re.findall(r'[fiu]\d+(?=x)', n) or 'i')[-1]
    return 4 if t in ('__m128', '__m256', '__m512') else 8 if t in ('__m128d', '__m256d', '__m512d') else 0 if not (t.startswith('float') or t[0] == 'f') else 4 if '32' in t else 2 if '16' in t else 8
for i in range(0, len(names), per):
    s, l = HEAD, names[i:i + per]
    for n in l:
        ps, ret, cs, fs = calls[n]
        body = f'    let mut h = H(7); let mut b: Buf = val(0);\n    unsafe {{ SEED = {zlib.crc32(n.encode()) if RAND is None else zlib.crc32(f'{n}{RAND}'.encode())}; for _ in 0..5 {{\n'
        for c in cs:
            g = '::<' + ', '.join(map(str, c)) + '>' if c else ''
            al = []
            for p in ps:
                if p.startswith('*'):
                    e = p.split(' ')[-1]; body += f'        fill(b.0.as_mut_ptr(), 128, {how(e)});\n'; al.append(('&mut *(' if X86 and ret in ('u8', 'u32', 'u64') and '*mut u' in p else '(') + f'b.0.as_mut_ptr() as {p})')
                elif re.search(r'qtb[lx]|vtb[lx]', n) and p == ps[-1]: al.append(f'val::<{p}>(0)')
                else: al.append(f'val::<{p}>({how(p, n)})')
            body += f'        let r = {n}{g}({", ".join(al)}); h.add(r);' + (' h.add(core::ptr::read(&b));' if any(p.startswith('*mut') for p in ps) else '') + '\n'
        s += '' if X86 and not fs else f'#[target_feature(enable = "{",".join(sorted(fs)) if X86 else "simd128,relaxed-simd" if WASM else "neon,aes,sha2,sha3,crc,dotprod,i8mm,rdm,fcma,frintts,jsconv,fp16,fhm"}")]\n'
        s += f'#[inline(never)]\nunsafe fn t_{n}() {{\n{body}    }} }}\n    ' + (f'say("{n}", h.0);' if WASM else f'printf(b"{n} %016llx\\n\\0".as_ptr(), h.0); fflush(0 as *mut u8);') + '\n}\n'
    s += 'fn run() -> i32 { unsafe {\n' + ''.join(f'    t_{n}();\n' for n in l) + '} 0 }\n'
    open(f'{out}/n{i // per:02}.rs', 'w').write(s)
print(len(names), 'fns,', (len(names) + per - 1) // per, 'programs')
