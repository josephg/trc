#!/usr/bin/env python3
"""neontest.py OUTDIR [N] [REGEX]: programs that call each stable fn of core::arch::aarch64 with some operands and print a hash of what it gives, N fns (300) in each.

They need neither std nor our core: rustc compiles them as they are, derust with `--cfg derust_real --extern core=..`, a real core with core_arch (tools/realcore.py).
"""
import re, sys, os, subprocess, zlib
out, per, want = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 300, re.compile(sys.argv[3] if len(sys.argv) > 3 else '')
CORE = subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip() + '/lib/rustlib/src/rust/library/stdarch/crates/core_arch/src'
I8MM = subprocess.run(['sysctl', '-n', 'hw.optional.arm.FEAT_I8MM'], capture_output=True, text=True).stdout.strip() != '0'
VEC = re.compile(r'(?:int|uint|poly|float)(\d+)x(\d+)(?:x(\d))?_t$')
NUM = {'i8', 'i16', 'i32', 'i64', 'u8', 'u16', 'u32', 'u64', 'f32', 'f64', 'p8', 'p16', 'p64', 'p128'}
OK = {'neon', 'aes', 'sha2', 'sha3', 'crc', 'dotprod', 'i8mm', 'rdm', 'fcma', 'frintts', 'jsconv', 'v8', 'crypto', 'fp-armv8', 'v7'}
calls = {}
for f in ('arm_shared/neon/generated.rs', 'arm_shared/neon/mod.rs', 'aarch64/neon/generated.rs', 'aarch64/neon/mod.rs', 'arm_shared/crc.rs', 'aarch64/crc.rs', 'arm_shared/crypto.rs'):
    if not os.path.exists(f'{CORE}/{f}'): continue
    t = open(f'{CORE}/{f}').read()
    for m in re.finditer(r'((?:^#\[(?:[^\n]|\n(?!\n|pub|#\[))*\n)+)pub (?:const )?(?:unsafe )?fn (\w+)(<[^>]*>)?\s*\(([^)]*)\)\s*(?:->\s*([^\s{]+)\s*)?\{(.*?)^\}', t, re.M | re.S):
        at, name, gen, args, ret, body = m.groups()
        if re.search('mmla|sudot|usdot', name) and not I8MM or not want.search(name) or 'cfg(target_arch = "arm")' in at and 'not(' not in at: continue
        if 'unstable(feature' in re.sub(r'target_arch = "arm",\s*unstable|cfg_attr\(\s*target_arch = "arm".*?unstable', '', at, flags=re.S): continue
        if 'target_endian = "big"' in at and 'not(target_endian' not in at: continue
        fs = {x for y in re.findall(r'target_feature\(enable = "([^"]*)"', at) for x in y.split(',')}
        if not fs <= OK: continue
        ps = [x.split(':', 1)[1].strip() for x in re.split(r',\s*', args.strip()) if ':' in x]
        ret = ret or '()'
        types = ps + [ret]
        if any('16x' in p and p.startswith('float') or 'f16' in p for p in types): continue
        if any(not (VEC.match(p.split(' ')[-1]) or p.split(' ')[-1] in NUM or p == '()' or p.startswith('*')) for p in types): continue
        cs = [[]]
        for g in re.findall(r'const (\w+)\s*:', gen or ''):
            lo, hi = 0, 0
            if r := re.search(rf'static_assert!\(\s*{g} >= (-?\d+) && {g} <= (-?\d+)', body): lo, hi = int(r[1]), int(r[2])
            elif r := re.search(rf'static_assert!\(\s*{g} == (\d+)(?: \|\| {g} == (\d+))*', body): lo, hi = int(r[1]), int(r[1])
            elif r := re.search(rf'static_assert_uimm_bits!\(\s*{g}, (\d+)', body): lo, hi = 0, (1 << int(r[1])) - 1
            elif 'static_assert' in body and g in body: continue
            # Some of their own checks allow too much.
            if 'LANE' in g or 'IMM5' in g and 'get' in name: hi = min(hi, max(int(VEC.match(p)[2]) for p in ps if VEC.match(p)) - 1)
            if re.match('vcvt.*32', name) and '64' not in name: hi = min(hi, 32)
            cs = [c + [v] for c in cs for v in sorted({lo, hi, (lo + hi) // 2})]
        calls[name] = (ps, ret, cs[:9])
HEAD = '''#![no_std]
#![cfg_attr(not(derust_real), no_main)]
#![allow(warnings)]
#![feature(stdarch_neon_dotprod, stdarch_neon_i8mm, stdarch_neon_sha3, stdarch_neon_fcma, stdarch_neon_ftts)]
use core::arch::aarch64::*;
#[cfg(not(derust_real))]
#[panic_handler]
fn ph(_: &core::panic::PanicInfo) -> ! { unsafe { abort() } }
#[cfg(derust_real)]
#[export_name = "panic_impl"]
fn ph(_: &core::panic::PanicInfo) -> ! { unsafe { abort() } }
#[link(name = "System")]
extern "C" { fn abort() -> !; fn printf(f: *const u8, ...) -> i32; fn fflush(f: *mut u8) -> i32; }
type p128 = u128; type p64 = u64; type p16 = u16; type p8 = u8;
static mut SEED: u64 = 1;
fn next() -> u64 { unsafe { SEED = SEED.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); let x = SEED; (x ^ x >> 29).wrapping_mul(0x9E3779B97F4A7C15) >> 7 } }
/// How: 0 any bits, small numbers, or those at the ends; 4, 8: floats.
fn fill(p: *mut u8, n: usize, how: usize) {
    let mut i = 0;
    let m = next() % 4;
    while i < n { unsafe {
        let r = next();
        if how == 4 { let v = [r as i32 as f32 / 65536.0, (r % 9) as f32 - 4.5, f32::from_bits(r as u32 & 0xbfff_ffff), (r as i16) as f32 / 8.0][m as usize]; (p.add(i) as *mut f32).write_unaligned(v); i += 4; }
        else if how == 8 { let v = [r as i64 as f64 / 65536.0, (r % 9) as f64 - 4.5, f64::from_bits(r & 0xbfff_ffff_ffff_ffff), (r as i16) as f64 / 8.0][m as usize]; (p.add(i) as *mut f64).write_unaligned(v); i += 8; }
        else { *p.add(i) = [r as u8, r as u8, (r % 20) as u8, [0x7f, 0x80, 0xff, 0, 1][(r % 5) as usize]][m as usize]; i += 1; }
    } }
}
fn val<T>(how: usize) -> T { let mut x = core::mem::MaybeUninit::<T>::uninit(); fill(x.as_mut_ptr() as *mut u8, size_of::<T>(), how); unsafe { x.assume_init() } }
#[repr(C, align(16))]
struct Buf([u8; 128]);
struct H(u64);
impl H { fn add<T>(&mut self, x: T) { let p = &x as *const T as *const u8; for i in 0..size_of::<T>() { self.0 = (self.0 ^ unsafe { *p.add(i) } as u64).wrapping_mul(0x100000001b3); } } }
#[cfg(derust_real)]
fn main() { run(); }
#[cfg(not(derust_real))]
#[no_mangle]
pub extern "C" fn main() -> i32 { run() }
'''
os.makedirs(out)
names = sorted(calls)
def how(t): return 0 if not (t.startswith('float') or t[0] == 'f') else 4 if '32' in t else 8
for i in range(0, len(names), per):
    s, l = HEAD, names[i:i + per]
    for n in l:
        ps, ret, cs = calls[n]
        body = f'    let mut h = H(7); let mut b: Buf = val(0);\n    unsafe {{ SEED = {zlib.crc32(n.encode())}; for _ in 0..5 {{\n'
        for c in cs:
            g = '::<' + ', '.join(map(str, c)) + '>' if c else ''
            al = []
            for p in ps:
                if p.startswith('*'):
                    e = p.split(' ')[-1]; body += f'        fill(b.0.as_mut_ptr(), 128, {how(e)});\n'; al.append(f'b.0.as_mut_ptr() as {p}')
                elif re.search(r'qtb[lx]|vtb[lx]', n) and p == ps[-1]: al.append(f'val::<{p}>(0)')
                else: al.append(f'val::<{p}>({how(p)})')
            body += f'        let r = {n}{g}({", ".join(al)}); h.add(r);' + (' h.add(core::ptr::read(&b));' if any(p.startswith('*mut') for p in ps) else '') + '\n'
        s += f'#[target_feature(enable = "neon,aes,sha2,sha3,crc,dotprod,i8mm,rdm,fcma,frintts,jsconv")]\n#[inline(never)]\nunsafe fn t_{n}() {{\n{body}    }} }}\n    printf(b"{n} %016llx\\n\\0".as_ptr(), h.0); fflush(0 as *mut u8);\n}}\n'
    s += 'fn run() -> i32 { unsafe {\n' + ''.join(f'    t_{n}();\n' for n in l) + '} 0 }\n'
    open(f'{out}/n{i // per:02}.rs', 'w').write(s)
print(len(names), 'fns,', (len(names) + per - 1) // per, 'programs')
