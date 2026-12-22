//! Would images that hold only their own crate load as fast as those that hold all below them? A model, outside of the compiler, on real images.
//!   layers gen OUT I0 I1 ..    I0 is the image of core, each other one stands on the one before. Writes OUT/0 OUT/1 .. with only what is new, and prints sizes.
//!   layers whole IN            loads one image as the compiler does: a mapping or a copy per section
//!   layers load OUT N          loads layers 0 to N, one after the other: what is new as above, then the changes in what is below
//!   layers find OUT N M        looks for M names that no layer has, and for M that the lowest has, in N+1 tables one after the other and in one
//! Build: rustc -O layers.rs. The structures are those of core/src/image.rs at 597a953.
use std::{collections::HashMap, fs::File, io::Write, os::fd::AsRawFd, os::unix::fs::FileExt, time::Instant};
const ALIGN: usize = 1 << 14; const SMALL: usize = 32 << 10; const HEAD: usize = 8 * (5 + 12 + 16 + 8); const REG: usize = 31;
extern "C" { fn mmap(p: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8; }
const ANON: i32 = if cfg!(target_os = "macos") { 0x1000 | 0x40 } else { 0x20 | 0x4000 };
fn w(b: &[u8], i: usize) -> usize { u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap()) as usize }
fn reserve(n: usize) -> *mut u8 { unsafe { let p = mmap(std::ptr::null_mut(), n, 3, 2 | ANON, -1, 0); assert!(p as isize != -1); p.add(p.align_offset(ALIGN)) } }
fn map(f: &File, n: usize) -> &'static [u8] { unsafe { let p = mmap(std::ptr::null_mut(), n, 1, 2, f.as_raw_fd(), 0); assert!(p as isize != -1); std::slice::from_raw_parts(p, n) } }
struct Img { b: Vec<u8>, secs: Vec<(usize, usize, usize, usize)> }
// Words of the head: 0 magic, 1 compiler, 2 target, 3 size, 4 sum, 5 6 info, 7 8 secs, 9 10 symtab, 11 12 keys, 13 14 names, 15 16 types, 17.. parts
fn read(p: &str) -> Img { let b = std::fs::read(p).unwrap(); let (o, n) = (w(&b, 7), w(&b, 8)); let secs = (0..n / 32).map(|i| { let s = &b[o + i * 32..]; (w(s, 0) & 0xffff_ffff, w(s, 1), w(s, 2), w(s, 3)) }).collect(); Img { b, secs } }
fn names(m: &Img) -> HashMap<u64, [u8; 24]> { let (o, n) = (w(&m.b, 13), w(&m.b, 14)); m.b[o..o + n].chunks(24).filter(|c| w(c, 0) != 0).map(|c| (w(c, 0) as u64, c.try_into().unwrap())).collect() }
fn words(m: &Img, i: usize) -> usize { let (o, n) = (w(&m.b, i), w(&m.b, i + 1)); m.b[o..o + n].chunks(8).filter(|c| w(c, 0) != 0).count() }
fn home(key: u64) -> usize { (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24) as usize ^ (key as u32 - 1) as usize }
fn table(l: &[[u8; 24]]) -> Vec<u8> { let c = (l.len() * 2 + 2).next_power_of_two(); let mut t = vec![0u8; c * 24]; for e in l { let mut i = home(w(e, 0) as u64) & (c - 1); while w(&t[i * 24..], 0) != 0 { i = (i + 1) & (c - 1); } t[i * 24..i * 24 + 24].copy_from_slice(e); } t }
/// A file of ours: number of sections and patches, size, then (region, at, off, len) each, patches with their bytes in one piece, the names.
fn gen(out: &str, l: &[String]) {
    let mut old: Option<Img> = None;
    for (k, p) in l.iter().enumerate() {
        let m = read(p);
        let (mut secs, mut patches): (Vec<(usize, usize, Vec<u8>)>, Vec<(usize, usize, Vec<u8>)>) = (vec![], vec![]);
        for &(r, at, off, len) in &m.secs {
            // What of this section is in one of the image below?
            let mut s = at; let e = at + len; let b = |x: usize| m.b[off + x - at];
            let mut below: Vec<_> = old.iter().flat_map(|o| o.secs.iter().filter(|x| x.0 == r && x.1 < e && x.1 + x.3 > at)).copied().collect(); below.sort();
            for (_, a2, o2, l2) in below {
                let (x, y) = (a2.max(s), (a2 + l2).min(e));
                if x > s { secs.push((r, s, m.b[off + s - at..off + x - at].to_vec())); }
                let q = &old.as_ref().unwrap().b;
                let mut i = x;
                while i < y { if b(i) == q[o2 + i - a2] { i += 1; continue; } let s = i & !7; let mut z = i; while z < y && z < i + 4096 && (z..(z + 32).min(y)).any(|j| b(j) != q[o2 + j - a2]) { z += 1; } z = z.next_multiple_of(8).min(y); patches.push((r, s.max(x), m.b[off + s.max(x) - at..off + z - at].to_vec())); i = z; }
                s = y;
            }
            if s < e { secs.push((r, s, m.b[off + s - at..off + e - at].to_vec())); }
        }
        // Pages of zeros at the end of a region are not there.
        secs.retain(|s| s.2.iter().any(|b| *b != 0));
        let (n, o) = (names(&m), old.as_ref().map(names).unwrap_or_default());
        let new: Vec<[u8; 24]> = n.iter().filter(|(k, v)| o.get(k) != Some(v)).map(|x| *x.1).collect();
        let nt = table(&new);
        let (mut f, mut dir) = (vec![0u8; ALIGN], vec![]);
        for (r, at, b) in secs.iter() { let o = if b.len() > SMALL { f.len().next_multiple_of(ALIGN) + at % ALIGN } else { f.len().next_multiple_of(64) }; f.resize(o, 0); f.extend(b); if b.len() > SMALL { f.resize(f.len().next_multiple_of(ALIGN), 0); } dir.push([*r, *at, o, b.len()]); }
        let o = f.len().next_multiple_of(64); f.resize(o, 0);
        for (r, at, b) in &patches { dir.push([*r, *at, f.len(), b.len()]); f.extend(b); }
        let o = f.len().next_multiple_of(ALIGN); f.resize(o, 0); f.extend(&nt);
        let d = f.len().next_multiple_of(64); f.resize(d, 0); for x in &dir { for y in x { f.extend((*y as u64).to_le_bytes()); } }
        let own = |i: usize| words(&m, i) - old.as_ref().map_or(0, |o| words(o, i));
        let extra = own(11) * 24 + own(15) * 16; let z = f.len() + extra; f.resize(z.next_multiple_of(ALIGN), 1); // symbols and types, as large as they would be
        for (i, x) in [secs.len(), patches.len(), f.len(), o, nt.len(), d].iter().enumerate() { f[i * 8..i * 8 + 8].copy_from_slice(&(*x as u64).to_le_bytes()); }
        File::create(format!("{out}/{k}")).unwrap().write_all(&f).unwrap();
        println!("{k}: whole {:.2} MB, own {:.2} MB; {} sections, {} changes of {} bytes below, {} of {} names new or changed, {} symbols, {} types new", m.b.len() as f64 / 1e6, f.len() as f64 / 1e6, secs.len(), patches.len(), patches.iter().map(|p| p.2.len()).sum::<usize>(), new.len(), n.len(), own(11), own(15));
        old = Some(m);
    }
}
fn regions() -> Vec<*mut u8> { (0..REG).map(|_| reserve(1 << 31)).collect() }
fn put(to: &[*mut u8], f: &File, m: &[u8], r: usize, at: usize, off: usize, len: usize) { unsafe {
    let p = to[r].add(at);
    if len <= SMALL { return std::ptr::copy_nonoverlapping(m.as_ptr().add(off), p, len); }
    // The page that the layer below ends in is copied, whole pages are mapped.
    let h = (ALIGN - at % ALIGN) % ALIGN;
    std::ptr::copy_nonoverlapping(m.as_ptr().add(off), p, h);
    assert!(mmap(p.add(h), len - h, 3, 2 | 0x10, f.as_raw_fd(), (off + h) as i64) as isize != -1);
} }
fn head(p: &str, n: usize) -> (File, &'static [u8]) { let f = File::open(p).unwrap(); let md = f.metadata().unwrap(); let mut h = [0u8; HEAD]; f.read_exact_at(&mut h, 0).unwrap(); let m = map(&f, w(&h, n).min(md.len() as usize)); (f, m) }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "gen" => gen(&a[1], &a[2..]),
        "whole" => { let to = regions(); let t = Instant::now(); let (f, m) = head(&a[1], 3); let (o, n) = (w(m, 7), w(m, 8)); for s in m[o..o + n].chunks(32) { put(&to, &f, m, w(s, 0) & 0xffff_ffff, w(s, 1), w(s, 2), w(s, 3)); } println!("{:.3}", t.elapsed().as_secs_f64() * 1e3); }
        "load" => { let to = regions(); let t = Instant::now(); for i in 0..=a[2].parse().unwrap() { let (f, m) = head(&format!("{}/{i}", a[1]), 2); let (n, d) = (w(m, 0) + w(m, 1), w(m, 5)); for (k, s) in m[d..d + n * 32].chunks(32).enumerate() { if k < w(m, 0) { put(&to, &f, m, w(s, 0), w(s, 1), w(s, 2), w(s, 3)); } else { unsafe { std::ptr::copy_nonoverlapping(m.as_ptr().add(w(s, 2)), to[w(s, 0)].add(w(s, 1)), w(s, 3)); } } } } println!("{:.3}", t.elapsed().as_secs_f64() * 1e3); }
        "find" => {
            let (n, k): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
            let t: Vec<&[u8]> = (0..=n).rev().map(|i| { let (_, m) = head(&format!("{}/{i}", a[1]), 2); &m[w(m, 3)..w(m, 3) + w(m, 4)] }).collect();
            let all: Vec<[u8; 24]> = t.iter().flat_map(|t| t.chunks(24)).filter(|c| w(c, 0) != 0).map(|c| c.try_into().unwrap()).collect();
            let low: Vec<u64> = t[n].chunks(24).map(|c| w(c, 0) as u64).filter(|k| *k != 0).collect();
            let one = table(&all); let one = [&one[..]];
            let look = |t: &[&[u8]], key: u64| t.iter().any(|t| { let c = t.len() / 24 - 1; let mut i = home(key); loop { let k = w(&t[(i & c) * 24..], 0) as u64; if k == key { return true; } if k == 0 { return false; } i += 1; } });
            for (what, l) in [("in no layer", (0..k).map(|i| (i as u64 * 7919 % 100_000) << 32 | (i as u64 * 104_729 % 50_000 + (1 << 27))).collect::<Vec<_>>()), ("in the lowest", (0..k).map(|i| low[i * 7919 % low.len()]).collect())] {
                for (name, t) in [("one after the other", &t[..]), ("in one", &one[..])] { let mut best = f64::MAX; for _ in 0..5 { let s = Instant::now(); let c = l.iter().filter(|k| look(t, **k)).count(); best = best.min(s.elapsed().as_secs_f64()); std::hint::black_box(c); } println!("{what}, {name}: {:.1} ns", best / k as f64 * 1e9); }
            }
        }
        _ => panic!(),
    }
}
