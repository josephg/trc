//! Standalone arm64 Mach-O writer: no linker, no codesign, no crates.
//!   rustc -O macho_demo.rs -o /tmp/macho_demo && /tmp/macho_demo emit /tmp/hello && /tmp/hello
//! `emit OUT [flags]`; flags (all optional, used to probe what the OS requires):
//!   dyldinfo         use LC_DYLD_INFO_ONLY opcodes instead of LC_DYLD_CHAINED_FIXUPS
//!   sigpage=N        log2 of the signature page size (default 14)
//!   hashtype=N       CodeDirectory hash type byte (default 2 = SHA-256)
//!   pad=BYTES        append filler to __text (for benchmarking)
//!   nouuid nobuildversion nosymtab nosections nosig nolinkersigned
//!   sdk=MAJOR msg=TEXT
//! `bench BYTES PATH` times hashing and output strategies; `vnode PATH` shows what happens when a
//! signed file that has already run is modified. PATH must contain a slash.
#![allow(clippy::all)]
use std::arch::aarch64::*;
use std::time::Instant;

const PAGE: u64 = 0x4000;
const BASE: u64 = 0x1_0000_0000;

#[derive(Clone)]
struct Opts { dyldinfo: bool, sigpage: u32, hashtype: u8, pad: usize, uuid: bool, buildver: bool,
    symtab: bool, sections: bool, sig: bool, linker_signed: bool, sdk: u32, msg: String }
impl Default for Opts { fn default() -> Self { Opts { dyldinfo: false, sigpage: 14, hashtype: 2, pad: 0,
    uuid: true, buildver: true, symtab: true, sections: true, sig: true, linker_signed: true, sdk: 11,
    msg: "hello from a linkerless mach-o\n".into() } } }

#[derive(Default)]
struct B(Vec<u8>);
impl B {
    fn u8(&mut self, v: u8) { self.0.push(v) }
    fn u16(&mut self, v: u16) { self.0.extend(v.to_le_bytes()) }
    fn u32(&mut self, v: u32) { self.0.extend(v.to_le_bytes()) }
    fn u64(&mut self, v: u64) { self.0.extend(v.to_le_bytes()) }
    fn be32(&mut self, v: u32) { self.0.extend(v.to_be_bytes()) }
    fn be64(&mut self, v: u64) { self.0.extend(v.to_be_bytes()) }
    fn name16(&mut self, s: &str) { let mut b = [0u8; 16]; b[..s.len()].copy_from_slice(s.as_bytes()); self.0.extend(b) }
    fn bytes(&mut self, s: &[u8]) { self.0.extend(s) }
    fn align(&mut self, a: usize) { while self.0.len() % a != 0 { self.0.push(0) } }
    fn len(&self) -> usize { self.0.len() }
}
fn up(x: u64, a: u64) -> u64 { (x + a - 1) & !(a - 1) }
fn uleb(b: &mut B, mut v: u64) { loop { let x = (v & 0x7f) as u8; v >>= 7; if v == 0 { b.u8(x); break } b.u8(x | 0x80) } }

fn adrp(rd: u32, pc: u64, target: u64) -> u32 {
    let d = ((target >> 12) as i64 - (pc >> 12) as i64) as u32;
    0x9000_0000 | (d & 3) << 29 | ((d >> 2) & 0x7ffff) << 5 | rd
}
fn ldr_x(rt: u32, rn: u32, off: u64) -> u32 { 0xF940_0000 | ((off as u32 / 8) & 0xfff) << 10 | rn << 5 | rt }

/// Emits: fn main() { for b in MSG { putchar(b) } return 0 }  where MSG is a {ptr,len} in __DATA_CONST.
fn build(o: &Opts) -> Vec<u8> {
    // ---- 1. load command sizes are fixed up front, so all offsets are known before writing ----
    let nsect_text = if o.sections { 2 } else { 0 };
    let nsect_data = if o.sections { 1 } else { 0 };
    let mut cmds: Vec<usize> = vec![72, 72 + 80 * nsect_text, 72 + 80 * nsect_data, 72, // segments
        if o.dyldinfo { 48 } else { 16 }, 32 /*dylinker*/, 24 /*main*/, 56 /*dylib*/];
    if o.symtab { cmds.push(24); cmds.push(80) }
    if o.uuid { cmds.push(24) }
    if o.buildver { cmds.push(24) }
    if o.sig { cmds.push(16) }
    let sizeofcmds: usize = cmds.iter().sum();

    // ---- 2. text ----
    let text_off = up(32 + sizeofcmds as u64, 16);
    let ncode = 18 * 4;
    let str_off = text_off + ncode;
    let pad_off = up(str_off + o.msg.len() as u64, 4);
    let text_end = pad_off + o.pad as u64;
    let text_size = up(text_end, PAGE);          // __TEXT filesize == vmsize
    let data_off = text_size;                    // __DATA_CONST: got[0], then MSG {ptr,len}
    let (got, msg_slot) = (BASE + data_off, BASE + data_off + 8);
    let pc = BASE + text_off;
    let stub = pc + 15 * 4;
    let code: [u32; 18] = [
        0xA9BE7BFD,                               // stp x29,x30,[sp,#-32]!
        0x910003FD,                               // mov x29,sp
        0xA90153F3,                               // stp x19,x20,[sp,#16]
        adrp(8, pc + 12, msg_slot),               // adrp x8, MSG
        0x91000108 | ((msg_slot & 0xfff) as u32) << 10, // add x8,x8,:lo12:MSG
        0xA9405113,                               // ldp x19,x20,[x8]
        0xB40000B4,                               // cbz x20,+5 (epilogue)
        0x38401660,                               // ldrb w0,[x19],#1
        0x94000000 | (((stub - (pc + 32)) / 4) as u32), // bl stub
        0xD1000694,                               // sub x20,x20,#1
        0x17FFFFFC,                               // b -4 (cbz)
        0x52800000,                               // mov w0,#0
        0xA94153F3,                               // ldp x19,x20,[sp,#16]
        0xA8C27BFD,                               // ldp x29,x30,[sp],#32
        0xD65F03C0,                               // ret
        adrp(16, stub, got), ldr_x(16, 16, got & 0xfff), 0xD61F0200, // stub: adrp/ldr/br x16
    ];

    // ---- 3. linkedit ----
    let le_off = data_off + PAGE;
    let mut le = B::default();
    let (mut rebase, mut bind) = ((0, 0), (0, 0));
    if o.dyldinfo {
        le.u8(0x11); le.u8(0x22); uleb(&mut le, 8); le.u8(0x51); le.u8(0); le.align(8);
        rebase = (0usize, le.len());
        let s = le.len();
        le.u8(0x11); le.u8(0x40); le.bytes(b"_putchar\0"); le.u8(0x51); le.u8(0x72); uleb(&mut le, 0); le.u8(0x90); le.u8(0); le.align(8);
        bind = (s, le.len() - s);
    } else {
        // dyld_chained_fixups_header (28) + pad, starts_in_image @32, starts_in_segment @56, imports @80, symbols @84
        for v in [0u32, 32, 80, 84, 1, 1, 0, 0] { le.u32(v) }
        for v in [4u32, 0, 0, 24, 0, 0] { le.u32(v) }       // seg_count, seg_info_offset[4], pad
        le.u32(24); le.u16(PAGE as u16); le.u16(6);         // size, page_size, DYLD_CHAINED_PTR_64_OFFSET
        le.u64(data_off); le.u32(0); le.u16(1); le.u16(0);  // segment_offset, max_valid, page_count, page_start[0]
        le.u32(1 | 0 << 8 | 1 << 9);                        // import: ordinal 1, strong, name_offset 1
        le.bytes(b"\0_putchar\0"); le.align(8);
    }
    let fix_size = le.len();
    let (mut symoff, mut stroff, mut strsize, mut indoff) = (0, 0, 0, 0);
    if o.symtab {
        symoff = le.len();
        le.u32(1); le.u8(0x0f); le.u8(1); le.u16(0); le.u64(pc);        // _main: N_SECT|N_EXT, sect 1
        le.u32(7); le.u8(0x01); le.u8(0); le.u16(0x0100); le.u64(0);    // _putchar: N_UNDF|N_EXT, ordinal 1
        indoff = le.len(); le.u32(1); le.u32(1);                        // stub, got -> symbol 1
        stroff = le.len(); le.bytes(b"\0_main\0_putchar\0"); le.align(8); strsize = le.len() - stroff;
    }
    le.align(16);
    let sig_off = le_off + le.len() as u64;
    let ident = b"demo\0";
    let hsz = if o.hashtype == 2 { 32 } else { 20 };
    let nslots = if o.sigpage == 0 { 1 } else { (sig_off + (1 << o.sigpage) - 1) >> o.sigpage };
    let sig_size = 20 + 88 + ident.len() as u64 + hsz * nslots;
    let le_size = le.len() as u64 + if o.sig { sig_size } else { 0 };

    // ---- 4. header + load commands ----
    let mut f = B(Vec::with_capacity((le_off + le_size) as usize));
    for v in [0xFEEDFACFu32, 0x0100_000C, 0, 2, cmds.len() as u32, sizeofcmds as u32, 0x0020_0085, 0] { f.u32(v) }
    let seg = |f: &mut B, n: &str, vm: u64, vs: u64, fo: u64, fs: u64, prot: u32, ns: usize, fl: u32| {
        f.u32(0x19); f.u32(72 + 80 * ns as u32); f.name16(n);
        for v in [vm, vs, fo, fs] { f.u64(v) }
        for v in [prot, prot, ns as u32, fl] { f.u32(v) }
    };
    let sect = |f: &mut B, n: &str, s: &str, a: u64, sz: u64, al: u32, fl: u32, r1: u32, r2: u32| {
        f.name16(n); f.name16(s); f.u64(a); f.u64(sz);
        for v in [(a - BASE) as u32, al, 0, 0, fl, r1, r2, 0] { f.u32(v) }
    };
    seg(&mut f, "__PAGEZERO", 0, BASE, 0, 0, 0, 0, 0);
    seg(&mut f, "__TEXT", BASE, text_size, 0, text_size, 5, nsect_text, 0);
    if o.sections {
        sect(&mut f, "__text", "__TEXT", pc, 15 * 4, 2, 0x8000_0400, 0, 0);
        sect(&mut f, "__stubs", "__TEXT", stub, 12, 2, 0x8000_0408, 0, 12);
    }
    seg(&mut f, "__DATA_CONST", BASE + data_off, PAGE, data_off, PAGE, 3, nsect_data, 0x10 /*SG_READ_ONLY*/);
    if o.sections { sect(&mut f, "__got", "__DATA_CONST", got, 8, 3, 6, 1, 0) }
    seg(&mut f, "__LINKEDIT", BASE + le_off, up(le_size, PAGE), le_off, le_size, 1, 0, 0);
    let le32 = le_off as u32;
    if o.dyldinfo {
        for v in [0x8000_0022u32, 48, le32 + rebase.0 as u32, rebase.1 as u32, le32 + bind.0 as u32, bind.1 as u32, 0, 0, 0, 0, 0, 0] { f.u32(v) }
    } else { for v in [0x8000_0034u32, 16, le32, fix_size as u32] { f.u32(v) } }
    f.u32(0xE); f.u32(32); f.u32(12); f.bytes(b"/usr/lib/dyld\0"); f.bytes(&[0; 6]);
    f.u32(0x8000_0028); f.u32(24); f.u64(text_off); f.u64(0);
    f.u32(0xC); f.u32(56); f.u32(24); f.u32(2); f.u32(0x0001_0000); f.u32(0x0001_0000);
    f.bytes(b"/usr/lib/libSystem.B.dylib\0"); f.bytes(&[0; 5]);
    if o.symtab {
        for v in [2, 24, le32 + symoff as u32, 2, le32 + stroff as u32, strsize as u32] { f.u32(v) }
        for v in [0xB, 80, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, le32 + indoff as u32, 2, 0, 0, 0, 0] { f.u32(v) }
    }
    if o.uuid { f.u32(0x1B); f.u32(24); f.bytes(&[0xDE, 0x50, 0x57, 0, 0, 0, 0x40, 0, 0x80, 0, 0, 0, 0, 0, 0, 1]) }
    if o.buildver { for v in [0x32u32, 24, 1, 0x000B_0000, o.sdk << 16, 0] { f.u32(v) } }
    if o.sig { for v in [0x1D, 16, sig_off as u32, sig_size as u32] { f.u32(v) } }
    assert_eq!(f.len(), 32 + sizeofcmds);

    // ---- 5. contents ----
    f.0.resize(text_off as usize, 0);
    for w in code { f.u32(w) }
    f.bytes(o.msg.as_bytes());
    f.0.resize(pad_off as usize, 0);
    let mut s = 0x9E37_79B9u32;
    for _ in 0..o.pad / 4 { s ^= s << 13; s ^= s >> 17; s ^= s << 5; f.u32(s) }
    f.0.resize(data_off as usize, 0);
    if o.dyldinfo { f.u64(0); f.u64(BASE + str_off) }
    else {
        f.u64(1 << 63 | 2 << 51 | 0);            // bind ordinal 0, next = 2*4 bytes
        f.u64(str_off);                          // rebase: target = offset from image base, next = 0
    }
    f.u64(o.msg.len() as u64);
    f.0.resize(le_off as usize, 0);
    f.bytes(&le.0);

    // ---- 6. signature: SuperBlob{ CodeDirectory } all big-endian ----
    if o.sig {
        let cd_len = (sig_size - 20) as u32;
        for v in [0xFADE_0CC0u32, sig_size as u32, 1, 0, 20] { f.be32(v) }
        for v in [0xFADE_0C02u32, cd_len, 0x20400, if o.linker_signed { 0x20002 } else { 2 },
            88 + ident.len() as u32, 88, 0, nslots as u32, sig_off as u32] { f.be32(v) }
        f.bytes(&[hsz as u8, o.hashtype, 0, o.sigpage as u8]);
        for _ in 0..4 { f.be32(0) }              // spare2, scatterOffset, teamOffset, spare3
        f.be64(0); f.be64(0); f.be64(text_size); f.be64(1); // codeLimit64, execSegBase/Limit/Flags(MAIN_BINARY)
        f.bytes(ident);
        let h0 = f.len();
        f.0.resize(h0 + (hsz * nslots) as usize, 0);
        let (data, tail) = f.0.split_at_mut(sig_off as usize);
        let hashes = &mut tail[h0 - sig_off as usize..];
        let ps = if o.sigpage == 0 { data.len() } else { 1 << o.sigpage };
        if hsz == 32 { hash_pages(data, ps, hashes, 0) } else {
            for (c, h) in data.chunks(ps).zip(hashes.chunks_mut(20)) {
                if o.hashtype == 1 { unsafe { CC_SHA1(c.as_ptr(), c.len() as u32, h.as_mut_ptr()); } }
                else { h.copy_from_slice(&sha256(c)[..20]) }
            }
        }
    }
    f.0
}

extern "C" {
    fn CC_SHA1(d: *const u8, n: u32, out: *mut u8) -> *mut u8;
    fn CC_SHA256(d: *const u8, n: u32, out: *mut u8) -> *mut u8;
    fn mmap(a: *mut u8, n: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8;
    fn munmap(a: *mut u8, n: usize) -> i32;
    fn msync(a: *mut u8, n: usize, f: i32) -> i32;
    fn clonefile(a: *const i8, b: *const i8, f: u32) -> i32;
}

/// threads = 0 picks automatically (serial below 1 MiB: thread start-up costs more than it saves).
fn hash_pages(data: &[u8], page: usize, out: &mut [u8], threads: usize) {
    let n = data.len().div_ceil(page);
    let t = if threads != 0 { threads } else if data.len() < 1 << 20 { 1 } else { 8 };
    // Two pages at a time; the (possibly short) tail one at a time.
    let run = |d: &[u8], o: &mut [u8]| {
        let full = d.len() / (2 * page);
        let (dh, dt) = d.split_at(full * 2 * page);
        let (oh, ot) = o.split_at_mut(full * 64);
        for (c, h) in dh.chunks_exact(2 * page).zip(oh.chunks_exact_mut(64)) {
            let r = unsafe { sha256_lanes([&c[..page], &c[page..]]) };
            h[..32].copy_from_slice(&r[0]); h[32..].copy_from_slice(&r[1]);
        }
        for (c, h) in dt.chunks(page).zip(ot.chunks_mut(32)) { h.copy_from_slice(&sha256(c)) }
    };
    if t == 1 { return run(data, out) }
    let per = n.div_ceil(t);
    std::thread::scope(|s| for (d, o) in data.chunks(per * page).zip(out.chunks_mut(per * 32)) { s.spawn(move || run(d, o)); });
}

const K: [u32; 64] = [
0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];

fn sha256(d: &[u8]) -> [u8; 32] { unsafe { sha256_lanes([d])[0] } }

/// Hash N equal-length buffers at once. The SHA-256 round instructions have multi-cycle latency but are
/// pipelined, so interleaving two pages on one core hides the dependency chain.
#[target_feature(enable = "sha2,neon")]
unsafe fn sha256_lanes<const N: usize>(d: [&[u8]; N]) -> [[u8; 32]; N] {
    const INIT: [u32; 8] = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let (mut a, mut e) = ([vld1q_u32(INIT.as_ptr()); N], [vld1q_u32(INIT.as_ptr().add(4)); N]);
    let len = d[0].len();
    for l in 0..N { assert_eq!(d[l].len(), len) }
    let mut p = [std::ptr::null(); N];
    for l in 0..N { p[l] = d[l].as_ptr() }
    for _ in 0..len / 64 { block(&mut a, &mut e, &p); for l in 0..N { p[l] = p[l].add(64) } }
    let r = len % 64;
    let n = if r < 56 { 64 } else { 128 };
    let mut t = [[0u8; 128]; N];
    for l in 0..N {
        t[l][..r].copy_from_slice(&d[l][len - r..]); t[l][r] = 0x80;
        t[l][n - 8..n].copy_from_slice(&(len as u64 * 8).to_be_bytes());
        p[l] = t[l].as_ptr();
    }
    for _ in 0..n / 64 { block(&mut a, &mut e, &p); for l in 0..N { p[l] = p[l].add(64) } }
    let mut o = [[0u8; 32]; N];
    for l in 0..N {
        vst1q_u8(o[l].as_mut_ptr(), vrev32q_u8(vreinterpretq_u8_u32(a[l])));
        vst1q_u8(o[l].as_mut_ptr().add(16), vrev32q_u8(vreinterpretq_u8_u32(e[l])));
    }
    o
}
#[inline] #[target_feature(enable = "sha2,neon")]
unsafe fn block<const N: usize>(sa: &mut [uint32x4_t; N], se: &mut [uint32x4_t; N], p: &[*const u8; N]) {
    let (mut a, mut e) = (*sa, *se);
    let z = vdupq_n_u32(0);
    let (mut w0, mut w1, mut w2, mut w3) = ([z; N], [z; N], [z; N], [z; N]);
    for l in 0..N {
        let ld = |i| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p[l].add(i))));
        w0[l] = ld(0); w1[l] = ld(16); w2[l] = ld(32); w3[l] = ld(48);
    }
    macro_rules! rnd { ($i:expr, $w:ident) => { let k = vld1q_u32(K.as_ptr().add($i * 4)); for l in 0..N {
        let wk = vaddq_u32($w[l], k); let na = vsha256hq_u32(a[l], e[l], wk); e[l] = vsha256h2q_u32(e[l], a[l], wk); a[l] = na; } } }
    macro_rules! sched { ($a:ident, $b:ident, $c:ident, $d:ident) => { for l in 0..N {
        $a[l] = vsha256su1q_u32(vsha256su0q_u32($a[l], $b[l]), $c[l], $d[l]); } } }
    macro_rules! four { ($i:expr) => { rnd!($i, w0); rnd!($i + 1, w1); rnd!($i + 2, w2); rnd!($i + 3, w3); } }
    macro_rules! next { () => { sched!(w0, w1, w2, w3); sched!(w1, w2, w3, w0); sched!(w2, w3, w0, w1); sched!(w3, w0, w1, w2); } }
    four!(0); next!(); four!(4); next!(); four!(8); next!(); four!(12);
    for l in 0..N { sa[l] = vaddq_u32(sa[l], a[l]); se[l] = vaddq_u32(se[l], e[l]); }
}

use std::{fs, io::Write, os::fd::AsRawFd, os::unix::fs::{FileExt, OpenOptionsExt}, process::Command};
fn create(p: &str) -> fs::File { fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o755).open(p).unwrap() }
fn write_fresh(p: &str, d: &[u8]) { let _ = fs::remove_file(p); create(p).write_all(d).unwrap() }
fn write_mmap(p: &str, d: &[u8], inval: bool) {
    let _ = fs::remove_file(p); let f = create(p); f.set_len(d.len() as u64).unwrap();
    unsafe { let m = mmap(std::ptr::null_mut(), d.len(), 3, 1, f.as_raw_fd(), 0); assert!(m as isize != -1);
        std::ptr::copy_nonoverlapping(d.as_ptr(), m, d.len());
        if inval { msync(m, d.len(), 2 /*MS_INVALIDATE*/); }
        munmap(m, d.len()); }
}
fn run(p: &str) -> String { match Command::new(p).output() { Ok(o) => format!("{:?} {:?}", o.status.to_string(), String::from_utf8_lossy(&o.stdout)), Err(e) => format!("spawn error {e}") } }
/// min and median of n timed runs, in microseconds
fn time(n: usize, mut setup: impl FnMut(), mut f: impl FnMut()) -> String {
    let mut v: Vec<f64> = (0..n).map(|_| { setup(); let t = Instant::now(); f(); t.elapsed().as_secs_f64() * 1e6 }).collect();
    v.sort_by(f64::total_cmp); format!("min {:9.1} us  median {:9.1} us", v[0], v[n / 2])
}

fn bench(pad: usize, p: &str) {
    let o = Opts { pad, ..Default::default() };
    let d = build(&o); let n = 21;
    println!("file {} bytes", d.len());
    let body = &d[..d.len() & !0x3fff]; let mut h = vec![0u8; body.len() / 4096 * 32 + 64];
    for (pg, t) in [(4096, 1), (16384, 1), (16384, 2), (16384, 4), (16384, 8)] {
        println!("  hash own-sha2 page={pg:5} threads={t}      {}", time(n, || {}, || hash_pages(body, pg, &mut h, t)));
    }
    println!("  hash CommonCrypto page=16384 threads=1 {}", time(n, || {}, || for (c, h) in body.chunks(16384).zip(h.chunks_mut(32)) { unsafe { CC_SHA256(c.as_ptr(), c.len() as u32, h.as_mut_ptr()); } }));
    println!("  write: create+write (no old file)      {}", time(n, || { let _ = fs::remove_file(p); }, || create(p).write_all(&d).unwrap()));
    println!("  write: unlink old + create + write     {}", time(n, || {}, || write_fresh(p, &d)));
    println!("  write: overwrite in place (pwrite)     {}", time(n, || {}, || fs::OpenOptions::new().write(true).open(p).unwrap().write_all_at(&d, 0).unwrap()));
    println!("  write: O_TRUNC + write                 {}", time(n, || {}, || fs::write(p, &d).unwrap()));
    println!("  write: unlink+create+ftruncate+mmap    {}", time(n, || {}, || write_mmap(p, &d, false)));
    println!("  write: same + msync(MS_INVALIDATE)     {}", time(n, || {}, || write_mmap(p, &d, true)));
    let tmp = format!("{p}.tmp");
    println!("  write: tmp + rename over old           {}", time(n, || {}, || { write_fresh(&tmp, &d); fs::rename(&tmp, p).unwrap() }));
    let (a, b) = (std::ffi::CString::new(p).unwrap(), std::ffi::CString::new(tmp.clone()).unwrap());
    println!("  patch: clonefile + 3 pages + rename    {}", time(n, || {}, || { assert_eq!(unsafe { clonefile(a.as_ptr(), b.as_ptr(), 0) }, 0);
        let f = fs::OpenOptions::new().write(true).open(&tmp).unwrap();
        for off in [0usize, d.len() / 2 & !0x3fff] { f.write_all_at(&d[off..off + 16384], off as u64).unwrap() }
        let s = d.len() - 1024; f.write_all_at(&d[s..], s as u64).unwrap(); drop(f); fs::rename(&tmp, p).unwrap() }));
    println!("  exec: first run of a fresh file        {}", time(n, || write_fresh(p, &d), || { assert!(run(p).contains("hello")) }));
    println!("  exec: repeated run                     {}", time(n, || {}, || { run(p); }));
}

/// Behaviour of modifying a signed file that has already run.
fn vnode_test(p: &str) {
    let (a, b) = (build(&Opts::default()), build(&Opts { msg: "HELLO FROM A LINKERLESS MACH-O\n".into(), ..Default::default() }));
    assert_eq!(a.len(), b.len());
    write_fresh(p, &a); println!("A fresh:                      {}", run(p));
    fs::OpenOptions::new().write(true).open(p).unwrap().write_all_at(&b, 0).unwrap(); println!("B pwrite in place after run:  {}", run(p));
    println!("  same again:                 {}", run(p));
    write_fresh(p, &a); run(p); fs::write(p, &b).unwrap(); println!("B O_TRUNC+write after run:    {}", run(p));
    write_fresh(p, &a); fs::OpenOptions::new().write(true).open(p).unwrap().write_all_at(&b, 0).unwrap(); println!("B in place, A never run:      {}", run(p));
    write_fresh(p, &a); run(p); write_fresh(p, &b); println!("B unlink+create after run:    {}", run(p));
    write_mmap(p, &a, false); println!("A via mmap, no msync:         {}", run(p));
    write_mmap(p, &a, true); println!("A via mmap + MS_INVALIDATE:   {}", run(p));
    write_fresh(p, &a); run(p);
    let t = format!("{p}.clone"); let _ = fs::remove_file(&t);
    let (x, y) = (std::ffi::CString::new(p).unwrap(), std::ffi::CString::new(t.clone()).unwrap());
    assert_eq!(unsafe { clonefile(x.as_ptr(), y.as_ptr(), 0) }, 0);
    fs::OpenOptions::new().write(true).open(&t).unwrap().write_all_at(&b, 0).unwrap(); fs::rename(&t, p).unwrap();
    println!("B clonefile+patch+rename:     {}", run(p));
}

/// First-exec latency: how much the OS charges for running a never-before-seen executable.
fn exec_test(pad: usize, p: &str) {
    let mut k = 0u32;
    let mut uniq = |ls: bool| { k += 1; build(&Opts { pad, linker_signed: ls, msg: format!("hello {k:08}-{:08}\n", std::process::id()), ..Default::default() }) };
    let n = 15; let ok = |p: &str| { let r = run(p); assert!(r.contains("hello"), "{r}") };
    let same = uniq(true);
    println!("exec latency, {} byte file", same.len());
    println!("  fresh inode, same bytes            {}", time(n, || write_fresh(p, &same), || ok(p)));
    println!("  fresh inode, unique bytes          {}", time(n, || write_fresh(p, &uniq(true)), || ok(p)));
    println!("  fresh inode, unique, not l-signed  {}", time(n, || write_fresh(p, &uniq(false)), || ok(p)));
    println!("  in-place pwrite, unique bytes      {}", time(n, || fs::OpenOptions::new().write(true).open(p).unwrap().write_all_at(&uniq(true), 0).unwrap(), || ok(p)));
    println!("  in-place pwrite, same bytes        {}", time(n, || fs::OpenOptions::new().write(true).open(p).unwrap().write_all_at(&same, 0).unwrap(), || ok(p)));
    println!("  untouched                          {}", time(n, || {}, || ok(p)));
    println!("  /usr/bin/true (reference)          {}", time(n, || {}, || { run("/usr/bin/true"); }));
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("emit") => {
            let mut o = Opts::default();
            for f in &a[3..] { let (k, v) = f.split_once('=').unwrap_or((f, ""));
                match k { "dyldinfo" => o.dyldinfo = true, "sigpage" => o.sigpage = v.parse().unwrap(), "hashtype" => o.hashtype = v.parse().unwrap(),
                    "pad" => o.pad = v.parse().unwrap(), "sdk" => o.sdk = v.parse().unwrap(), "nouuid" => o.uuid = false, "nobuildversion" => o.buildver = false, "nosymtab" => o.symtab = false,
                    "nosections" => o.sections = false, "nosig" => o.sig = false, "nolinkersigned" => o.linker_signed = false, "msg" => o.msg = v.into(), _ => panic!("{f}") } }
            write_fresh(&a[2], &build(&o));
        }
        Some("bench") => bench(a[2].parse().unwrap(), &a[3]),
        Some("exec") => exec_test(a[2].parse().unwrap(), &a[3]),
        Some("vnode") => vnode_test(&a[2]),
        _ => eprintln!("usage: macho_demo emit OUT [flags] | bench PAD_BYTES SCRATCH_PATH | exec PAD_BYTES SCRATCH_PATH | vnode SCRATCH_PATH"),
    }
}
