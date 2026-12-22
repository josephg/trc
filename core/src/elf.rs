//! Direct ELF executable writer (x86-64 Linux, dynamically linked with glibc). No linker, and nothing of the target is needed here:
//! symbols are looked up by name and version when the program starts.
use crate::{cg::*, glob::*, link::*, par::par, util::*};
use std::sync::atomic::{AtomicUsize, Ordering::*};

const PAGE: usize = 0x1000;
const INTERP: &[u8] = b"/lib64/ld-linux-x86-64.so.2\0";
/// What glibc 2.17 has, made by tools/glibc.py: files with versions on the first line, then each name with the place of its own there, sorted.
/// A reference has to say its version: without one it gets the oldest, which may be something else (the old `pthread_cond_t` is smaller, the
/// old `realpath` wants a buffer), or with a later glibc one that has changed since.
const GLIBC: &str = include_str!("glibc.txt");
/// File and version of a name. `None` if it is newer than 2.17 or not glibc's: then any library that the program has at the start will do.
fn version(name: &str) -> Option<(&'static str, &'static str)> {
    let s = GLIBC.as_bytes();
    let (first, line) = (GLIBC.find('\n').unwrap() + 1, |at: usize| s[..at].iter().rposition(|c| *c == b'\n').unwrap() + 1);
    let (mut lo, mut hi) = (first, s.len());
    while lo < hi {
        let m = line((lo + hi) / 2);
        let end = m + s[m..].iter().position(|c| *c == b' ').unwrap();
        match s[m..end].cmp(name.as_bytes()) { std::cmp::Ordering::Equal => return GLIBC[..first - 1].split(' ').nth(s[end + 1] as usize - 33).unwrap().split_once(':'), std::cmp::Ordering::Less => lo = end + 3, _ => hi = m }
    }
    None
}
/// Names that a static part of glibc has for programs, by means of others. Registers shift by one or a last argument is 0.
const PARTS: [(&str, &str, &[u8]); 11] = {
    // xor esi, esi; xor edx, edx | mov rdx, rsi; mov rsi, rdi; mov edi, 1 | mov r8d, ecx; mov rcx, rdx; mov rdx, rsi; mov esi, edi; mov edi, 1
    const STAT: &[u8] = &[0x48, 0x89, 0xf2, 0x48, 0x89, 0xfe, 0xbf, 1, 0, 0, 0];
    const AT: &[u8] = &[0x41, 0x89, 0xc8, 0x48, 0x89, 0xd1, 0x48, 0x89, 0xf2, 0x89, 0xfe, 0xbf, 1, 0, 0, 0];
    [("atexit", "__cxa_atexit", &[0x31, 0xf6, 0x31, 0xd2]), ("at_quick_exit", "__cxa_at_quick_exit", &[0x31, 0xf6]), ("pthread_atfork", "__register_atfork", &[0x31, 0xc9]),
        ("stat", "__xstat", STAT), ("lstat", "__lxstat", STAT), ("fstat", "__fxstat", STAT), ("stat64", "__xstat64", STAT), ("lstat64", "__lxstat64", STAT), ("fstat64", "__fxstat64", STAT),
        ("fstatat", "__fxstatat", AT), ("fstatat64", "__fxstatat64", AT)]
};
fn hash(s: &str) -> u32 { let mut h = 0u32; for c in s.bytes() { h = (h << 4).wrapping_add(c as u32); let g = h & 0xf000_0000; h = (h ^ g >> 24) & !g; } h }

pub fn link<C: Gen>(g: &G, cgs: &[C], batches: &[Batch], fnpos: &VArr<(u32, u32)>, insts: *const Batch, threads: usize) -> (*mut u8, usize) {
    // Position-independent, like what rustc makes. The code always is; only pointers in data need the loader.
    let fnobjs = g.fnobjs.lock().unwrap(); let fnobjs = &fnobjs.0;
    let o = order(g, cgs, batches, fnpos, insts, &fnobjs);
    let mut ext = externs(g, cgs, &o, &fnobjs, false);
    live(g, cgs, &o, fnpos, &fnobjs, &mut ext);
    let (mut names, exit) = imports(g, &ext);
    let cells = cells(g, cgs, &o, &mut names);
    let start = names.len();
    names.push("__libc_start_main");
    let mut parts = vec![]; // import, the one behind it, code
    for i in 0..start { if let Some(p) = PARTS.iter().find(|p| p.0 == names[i]) { let j = names.iter().position(|n| *n == p.1).unwrap_or_else(|| { names.push(p.1); names.len() - 1 }); parts.push((i, j, p.2)); } }
    let n = names.len();
    // Files and versions. As with a linker, libc comes last.
    let mut files: Vec<(&str, Vec<&str>)> = vec![];
    let mut vers: Vec<Option<(usize, usize)>> = vec![];
    let known: Vec<_> = names.iter().map(|n| version(n)).collect();
    for pass in [false, true] { for (f, _) in known.iter().flatten() { if (*f == "libc.so.6") == pass && files.iter().all(|x| x.0 != *f) { files.push((f, vec![])); } } }
    for k in &known { vers.push(k.map(|(f, v)| { let i = files.iter().position(|x| x.0 == f).unwrap(); let l = &mut files[i].1; (i, l.iter().position(|x| *x == v).unwrap_or_else(|| { l.push(v); l.len() - 1 })) })); }
    let ndyn = 12 + files.len();
    // After the code: a stub per import, for those whose address is taken; the panic routine; the entry point; `parts`.
    let (panic, entry) = (n * 6, n * 6 + 16);
    let mut p = place(g, o, &fnobjs, fnpos, Shape { hdr: crate::macho::HDR, stub: 6, extra: entry + 48 + parts.len() * 24, dhead: n * 8 + ndyn * 16, page: PAGE });
    for &(o, i) in &cells { p.oaddr[o] = (p.text + i * 8) as u64; }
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
    // A number per symbol (1: no version), and what the numbers mean.
    let first: Vec<usize> = files.iter().scan(2, |n, f| { let x = *n; *n += f.1.len(); Some(x) }).collect();
    let mut versym: Vec<u8> = vec![0, 0];
    for v in &vers { versym.extend((v.map_or(1, |(f, i)| first[f] + i) as u16).to_le_bytes()); }
    let (mut need, mut dynamic): (Vec<u8>, Vec<u64>) = (vec![], vec![]);
    for (i, (f, vs)) in files.iter().enumerate() {
        let (f, last) = (str(f.as_bytes(), &mut strs), i + 1 == files.len());
        dynamic.extend([1, f as u64]);
        need.extend(1u16.to_le_bytes()); need.extend((vs.len() as u16).to_le_bytes()); for v in [f, 16, if last { 0 } else { 16 + vs.len() * 16 }] { need.extend((v as u32).to_le_bytes()); }
        for (j, v) in vs.iter().enumerate() { need.extend(hash(v).to_le_bytes()); need.extend([0, 0]); need.extend(((first[i] + j) as u16).to_le_bytes()); for v in [str(v.as_bytes(), &mut strs), if j + 1 < vs.len() { 16 } else { 0 }] { need.extend((v as u32).to_le_bytes()); } }
    }
    let mut rela: Vec<u64> = vec![];
    let part = entry + 48; // `k`-th of `parts`: at `part + k * 24`
    for i in 0..n { let at = (got + i * 8) as u64; rela.extend(match parts.iter().position(|p| p.0 == i) { Some(k) => [at, 8, (part + k * 24) as u64], None => [at, (i as u64 + 1) << 32 | 6, 0] }); }
    let mut slots: Vec<(usize, u64)> = vec![];
    for i in 0..g.objs.len() { if p.oaddr[i] != 0 { for &(o, t, add) in &ob(i).relocs {
        if let Some(c) = cells.iter().find(|c| c.0 == t as usize) { rela.extend([p.oaddr[i] + o as u64, (c.1 as u64 + 1) << 32 | 1, add as u64]); continue; }
        slots.push((p.oaddr[i] as usize + o as usize, p.oaddr[t as usize] + add as u64)); } } }
    slots.sort_unstable();
    for s in &slots { rela.extend([s.0 as u64, 8, s.1]); }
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
        (2, 6, got + n * 8, got + n * 8, ndyn * 16, ndyn * 16, 8), (0x6474_e551, 6, 0, 0, 0, 0, 16),
    ];
    h.extend(3u16.to_le_bytes()); h.extend(62u16.to_le_bytes()); h.extend(1u32.to_le_bytes());
    for v in [entry as u64, 64, 0] { h.extend(v.to_le_bytes()); }
    h.extend(0u32.to_le_bytes());
    for v in [64u16, 56, phdrs.len() as u16, 64, 0, 0] { h.extend(v.to_le_bytes()); }
    for (t, f, off, va, fs, ms, al) in phdrs { h.extend(t.to_le_bytes()); h.extend(f.to_le_bytes()); for v in [off as u64, va as u64, va as u64, fs as u64, ms as u64, al as u64] { h.extend(v.to_le_bytes()); } }
    put(0, &h);
    // Stubs, panic routine (the stack may be misaligned: a leaf can trap), entry point.
    let rel = |at: usize, to: usize| put(at, &(to as i32 - at as i32 - 4).to_le_bytes());
    for i in 0..n { put(stubs + i * 6, &[0xff, 0x25]); rel(stubs + i * 6 + 2, got + i * 8); }
    for (k, &(_, j, c)) in parts.iter().enumerate() { let at = part + k * 24; put(at, c); put(at + c.len(), &[0xff, 0x25]); rel(at + c.len() + 2, got + j * 8); }
    put(panic, &[0x48, 0x83, 0xe4, 0xf0, 0xbf, 101, 0, 0, 0, 0xff, 0x15]); rel(panic + 11, got + exit * 8); // and rsp, -16; mov edi, 101; call [exit]
    // xor ebp, ebp; mov r9, rdx; pop rsi; mov rdx, rsp; and rsp, -16; push rax; push rsp; xor r8d, r8d; xor ecx, ecx; lea rdi, [main]; call [__libc_start_main]; hlt
    put(entry, &[0x31, 0xed, 0x49, 0x89, 0xd1, 0x5e, 0x48, 0x89, 0xe2, 0x48, 0x83, 0xe4, 0xf0, 0x50, 0x54, 0x45, 0x31, 0xc0, 0x31, 0xc9, 0x48, 0x8d, 0x3d]);
    rel(entry + 23, code(*g.main)); put(entry + 27, &[0xff, 0x15]); rel(entry + 29, got + start * 8); put(entry + 33, &[0xf4]);
    for i in 0..g.objs.len() { if p.oaddr[i] != 0 && p.oaddr[i] < p.dend as u64 { put(p.oaddr[i] as usize, &ob(i).bytes); } }
    let m = maddr as u64;
    // After the files: STRTAB, SYMTAB, STRSZ, SYMENT, RELA, RELASZ, RELAENT, FLAGS_1 (PIE), VERSYM, VERNEED, VERNEEDNUM, NULL
    dynamic.extend([5, m + ostr as u64, 6, m + osym as u64, 10, strs.len() as u64, 11, 24, 7, m + orela as u64, 8, rela.len() as u64 * 8, 9, 24, 0x6fff_fffb, 0x0800_0000, 0x6fff_fff0, m + over as u64, 0x6fff_fffe, m + oneed as u64, 0x6fff_ffff, files.len() as u64, 0, 0]);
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
            let t = match r.target >> 30 { 0 if x & RINST == 0 && g.fns[x as usize].body == 0 && g.fns[x as usize].import & crate::attr::OWN == 0 => got + g.fns[x as usize].import as usize * 8, 1 => p.oaddr[x as usize] as usize, 2 => panic, _ => code(x) };
            unsafe { (o.add(w) as *mut i32).write_unaligned(t as i32 - (bases[i] + w + 4) as i32); }
        }
    });
    (img.0, total)
}
