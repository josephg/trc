//! Direct ELF executable writer (x86-64 Linux, dynamically linked with glibc). No linker, and nothing of the target is needed here:
//! symbols are looked up by name and version when the program starts.
use crate::{cg::*, glob::*, link::*, par::par, util::*};
use std::sync::atomic::{AtomicUsize, Ordering::*};

const PAGE: usize = 0x1000;
const INTERP: &[u8] = b"/lib64/ld-linux-x86-64.so.2\0";
const NDYN: usize = 13;
/// Symbols that glibc has in several versions, and the one that programs built against 2.17 or later get. A reference without a version
/// gets the oldest, which may be something else: the old `pthread_cond_t` is smaller, the old `realpath` wants a buffer.
/// Only a few so far; the full list has to come from the version tables of glibc.
const VERSIONS: [(&str, &str); 8] = [("memcpy", "GLIBC_2.14"), ("realpath", "GLIBC_2.3"), ("pthread_cond_broadcast", "GLIBC_2.3.2"), ("pthread_cond_destroy", "GLIBC_2.3.2"), ("pthread_cond_init", "GLIBC_2.3.2"), ("pthread_cond_signal", "GLIBC_2.3.2"), ("pthread_cond_timedwait", "GLIBC_2.3.2"), ("pthread_cond_wait", "GLIBC_2.3.2")];
fn hash(s: &str) -> u32 { let mut h = 0u32; for c in s.bytes() { h = (h << 4).wrapping_add(c as u32); let g = h & 0xf000_0000; h = (h ^ g >> 24) & !g; } h }

pub fn link<C: Gen>(g: &G, cgs: &[C], batches: &[Batch], fnpos: &VArr<(u32, u32)>, insts: *const Batch, threads: usize) -> (*mut u8, usize) {
    // Position-independent, like what rustc makes. The code always is; only pointers in data need the loader.
    let pie = std::env::var_os("NOPIE").is_none(); // for measurements
    let base = if pie { 0u64 } else { 0x40_0000 };
    let (mut names, exit) = imports(g);
    let start = names.len();
    names.push("__libc_start_main");
    let n = names.len();
    // After the code: a stub per import, for those whose address is taken; the panic routine; the entry point.
    let (panic, entry) = (n * 6, n * 6 + 16);
    let p = place(g, cgs, batches, fnpos, insts, Shape { hdr: crate::macho::HDR, stub: 6, extra: entry + 48, dhead: n * 8 + NDYN * 16, page: PAGE });
    let (batches, bases, got) = (&p.batches[..], &p.bases[..], p.text);
    let (stubs, panic, entry) = (p.extra, p.extra + panic, p.extra + entry);
    let code = |t: u32| code_at(g, batches, bases, &p.ipos, fnpos, stubs, 6, t);
    if p.vend > 2 << 30 { fail(0, "program too large"); }
    let ob = |i: usize| unsafe { &*g.objs[i] };
    // Tables for the loader, in the file after the data and mapped on their own.
    let mut strs = vec![0u8];
    let str = |s: &[u8], strs: &mut Vec<u8>| { let o = strs.len(); strs.extend(s); strs.push(0); o };
    let mut sym = vec![0u8; 24];
    for s in &names { let o = str(s.as_bytes(), &mut strs) as u32; sym.extend(o.to_le_bytes()); sym.extend([0x12, 0, 0, 0]); sym.extend([0; 16]); }
    let libc = str(b"libc.so.6", &mut strs);
    // Versions: a number per symbol (1: none), and what the numbers mean.
    let mut vers: Vec<&str> = vec![];
    let mut versym: Vec<u8> = vec![0, 0];
    for s in &names { let v = VERSIONS.iter().find(|v| v.0 == *s).map_or(1, |v| 2 + vers.iter().position(|x| *x == v.1).unwrap_or_else(|| { vers.push(v.1); vers.len() - 1 }) as u16); versym.extend(v.to_le_bytes()); }
    let mut need: Vec<u8> = vec![];
    need.extend(1u16.to_le_bytes()); need.extend((vers.len() as u16).to_le_bytes()); for v in [libc as u32, 16, 0] { need.extend(v.to_le_bytes()); }
    for (i, v) in vers.iter().enumerate() { need.extend(hash(v).to_le_bytes()); need.extend([0, 0]); need.extend((i as u16 + 2).to_le_bytes()); need.extend((str(v.as_bytes(), &mut strs) as u32).to_le_bytes()); need.extend((if i + 1 < vers.len() { 16u32 } else { 0 }).to_le_bytes()); }
    let mut rela: Vec<u64> = vec![];
    for i in 0..n { rela.extend([base + (got + i * 8) as u64, (i as u64 + 1) << 32 | 6, 0]); }
    let mut slots: Vec<(usize, u64)> = vec![];
    for i in 0..g.objs.len() { if p.oaddr[i] != 0 { for &(o, t, add) in &ob(i).relocs { slots.push((p.oaddr[i] as usize + o as usize, base + p.oaddr[t as usize] + add as u64)); } } }
    slots.sort_unstable();
    if pie { for s in &slots { rela.extend([s.0 as u64, 8, s.1]); } }
    let (mfile, maddr) = (p.dend, p.vend); // file offset and address
    let (osym, ostr) = (32, 32 + sym.len());
    let orela = a(ostr + strs.len(), 8);
    let oneed = orela + rela.len() * 8;
    let over = oneed + need.len();
    let msize = over + versym.len();
    let total = mfile + msize;
    let c0 = cgs[batches[0].worker as usize].code();
    let inplace = batches[0].start == 0 && total <= c0.bytes() && batches.windows(2).all(|w| w[1].worker == w[0].worker && w[1].start == w[0].end);
    let img = Img(if inplace { c0.clear_tail(); unsafe { c0.p.sub(crate::macho::HDR) } } else { let p = reserve(total); all_used(threads, &[(p, total)]); p });
    let put = |off: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(off), b.len()) };
    let put64 = |off: usize, v: &[u64]| for (i, x) in v.iter().enumerate() { put(off + i * 8, &x.to_le_bytes()); };
    // Headers.
    let mut h: Vec<u8> = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
    let phdrs: [(u32, u32, usize, usize, usize, usize, usize); 7] = [ // type, flags, file offset, address, size in the file, in memory, alignment
        (6, 4, 64, 64, 56 * 7, 56 * 7, 8), (3, 4, mfile, maddr, INTERP.len(), INTERP.len(), 1),
        (1, 5, 0, 0, p.at, p.at, PAGE), (1, 6, p.text, p.text, p.dat - p.text, p.vend - p.text, PAGE), (1, 4, mfile, maddr, msize, msize, PAGE),
        (2, 6, got + n * 8, got + n * 8, NDYN * 16, NDYN * 16, 8), (0x6474_e551, 6, 0, 0, 0, 0, 16),
    ];
    h.extend((if pie { 3u16 } else { 2 }).to_le_bytes()); h.extend(62u16.to_le_bytes()); h.extend(1u32.to_le_bytes());
    for v in [base + entry as u64, 64, 0] { h.extend(v.to_le_bytes()); }
    h.extend(0u32.to_le_bytes());
    for v in [64u16, 56, phdrs.len() as u16, 64, 0, 0] { h.extend(v.to_le_bytes()); }
    for (t, f, off, va, fs, ms, al) in phdrs { h.extend(t.to_le_bytes()); h.extend(f.to_le_bytes()); for v in [off as u64, base + va as u64, base + va as u64, fs as u64, ms as u64, al as u64] { h.extend(v.to_le_bytes()); } }
    put(0, &h);
    // Stubs, panic routine (the stack may be misaligned: a leaf can trap), entry point.
    let rel = |at: usize, to: usize| put(at, &(to as i32 - at as i32 - 4).to_le_bytes());
    for i in 0..n { put(stubs + i * 6, &[0xff, 0x25]); rel(stubs + i * 6 + 2, got + i * 8); }
    put(panic, &[0x48, 0x83, 0xe4, 0xf0, 0xbf, 101, 0, 0, 0, 0xff, 0x15]); rel(panic + 11, got + exit * 8); // and rsp, -16; mov edi, 101; call [exit]
    // xor ebp, ebp; mov r9, rdx; pop rsi; mov rdx, rsp; and rsp, -16; push rax; push rsp; xor r8d, r8d; xor ecx, ecx; lea rdi, [main]; call [__libc_start_main]; hlt
    put(entry, &[0x31, 0xed, 0x49, 0x89, 0xd1, 0x5e, 0x48, 0x89, 0xe2, 0x48, 0x83, 0xe4, 0xf0, 0x50, 0x54, 0x45, 0x31, 0xc0, 0x31, 0xc9, 0x48, 0x8d, 0x3d]);
    rel(entry + 23, code(*g.main)); put(entry + 27, &[0xff, 0x15]); rel(entry + 29, got + start * 8); put(entry + 33, &[0xf4]);
    for i in 0..g.objs.len() { if p.oaddr[i] != 0 && p.oaddr[i] < p.dend as u64 { put(p.oaddr[i] as usize, &ob(i).bytes); } }
    if !pie { for (p, v) in &slots { put(*p, &v.to_le_bytes()); } }
    let m = base + maddr as u64;
    // NEEDED, STRTAB, SYMTAB, STRSZ, SYMENT, RELA, RELASZ, RELAENT, FLAGS_1 (PIE), VERSYM, VERNEED, VERNEEDNUM, NULL
    let dynamic: [u64; NDYN * 2] = [1, libc as u64, 5, m + ostr as u64, 6, m + osym as u64, 10, strs.len() as u64, 11, 24, 7, m + orela as u64, 8, rela.len() as u64 * 8, 9, 24, 0x6fff_fffb, if pie { 0x0800_0000 } else { 0 }, if vers.is_empty() { 0 } else { 0x6fff_fff0 }, m + over as u64, 0x6fff_fffe, m + oneed as u64, 0x6fff_ffff, 1, 0, 0];
    put64(got + n * 8, &dynamic);
    put(mfile, INTERP); put(mfile + osym, &sym); put(mfile + ostr, &strs); put64(mfile + orela, &rela); put(mfile + oneed, &need); put(mfile + over, &versym);
    // Code: copy and relocate per batch.
    let next = AtomicUsize::new(0);
    par(threads, |_| loop {
        let i = next.fetch_add(1, Relaxed);
        if i >= batches.len() { break; }
        let b = &batches[i];
        let c = &cgs[b.worker as usize];
        let o = unsafe { let o = { let r = &img; r.0 }.add(bases[i]); if !inplace { std::ptr::copy_nonoverlapping(c.code().p.add(b.start as usize), o, (b.end - b.start) as usize); } o };
        for r in &c.relocs()[b.r0 as usize..b.r1 as usize] {
            let w = (r.at - b.start) as usize;
            let x = r.target & 0x3fff_ffff;
            let t = match r.target >> 30 { 0 if x & RINST == 0 && g.fns[x as usize].body == 0 => got + g.fns[x as usize].import as usize * 8, 1 => p.oaddr[x as usize] as usize, 2 => panic, _ => code(x) };
            unsafe { (o.add(w) as *mut i32).write_unaligned(t as i32 - (bases[i] + w + 4) as i32); }
        }
    });
    (img.0, total)
}
