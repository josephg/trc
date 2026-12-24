// Loops that only write the same byte, which become a `memset`, and some that nearly do.
use std::hint::black_box as b;

#[derive(Clone, Copy, Debug, PartialEq)] struct Byte(u8);
#[derive(Clone, Copy, Debug)] struct Two(u16, u16);
#[inline(never)] fn zero(v: &mut [u64]) { v.fill(0); }
#[inline(never)] fn ones(v: &mut [i32]) { v.fill(-1); }
#[inline(never)] fn seven(v: &mut [u16]) { v.fill(7); }
#[inline(never)] fn same(v: &mut [u16]) { v.fill(0x0707); }
#[inline(never)] fn wide(v: &mut [u128]) { v.fill(0); }
#[inline(never)] fn given(v: &mut [u32], x: u32) { v.fill(x); }
#[inline(never)] fn bytes(v: &mut [Byte], x: u8) { v.fill(Byte(x)); }
#[inline(never)] fn byte(v: &mut [u8], x: u8) { for y in v.iter_mut() { *y = x; } }
#[inline(never)] fn low(v: &mut [u8], x: u32) { for y in v { *y = x as u8; } }
#[inline(never)] fn pairs(v: &mut [Two]) { for y in v { *y = Two(0, 0); } }
#[inline(never)] fn one_field(v: &mut [Two]) { for y in v { y.1 = 0; } }
#[inline(never)] fn bools(v: &mut [bool], x: bool) { for y in v { *y = x; } }
#[inline(never)] fn chars(v: &mut [char]) { for y in v { *y = '\0'; } }
#[inline(never)] fn floats(v: &mut [f64]) { for y in v { *y = 0.0; } }
#[inline(never)] fn none(v: &mut [Option<Box<u8>>]) { for y in v { *y = None; } }
#[inline(never)] fn rows(v: &mut [[u32; 5]]) -> usize { let mut n = 0; for r in v { for x in r.iter_mut() { *x = 0; } n += 1; } n }
#[inline(never)] fn counted(v: &mut [u32]) -> u32 { let mut n = 0; for x in v { *x = 0; n += 3; } n }
#[inline(never)] fn stops(v: &mut [u32], e: u32) { for x in v { if *x == e { break; } *x = 0; } }
#[inline(never)] fn by_step(v: &mut [u8]) { for x in v.iter_mut().step_by(2) { *x = 0; } }
#[inline(never)] fn back(v: &mut [u32]) { for x in v.iter_mut().rev() { *x = 0; } }
#[inline(never)] unsafe fn walk(mut p: *mut u32, end: *mut u32) -> *mut u32 { unsafe { while p != end { *p = 0; p = p.add(1); } } p }
#[inline(never)] unsafe fn ahead(mut p: *mut u32, end: *mut u32) { unsafe { while p != end { p = p.add(1); *p = 0; } } }
#[inline(never)] unsafe fn slow(mut p: *mut u8, end: *mut u8) { unsafe { while p != end { std::ptr::write_volatile(p, 0); p = p.add(1); } } }
#[inline(never)] fn twice(v: &mut [u32], w: &mut [u8], x: u8) -> usize { for y in v.iter_mut() { *y = 0; } for y in w.iter_mut() { *y = x; } v.len() + w.len() }
#[inline(never)] fn table(n: usize) -> u64 { let mut t = vec![1u64; n]; let mut s = 0; for r in 0..4 { t.fill(0); t[r] += r as u64 + 1; s = s * 10 + t.iter().sum::<u64>(); } s }

fn main() {
    for n in [0, 1, 2, 7, 33] {
        let (mut a, mut c, mut d, mut e, mut f) = (vec![5u64; n + 1], vec![5i32; n + 1], vec![5u16; n + 1], vec![5u128; n + 1], vec![5u32; n + 1]);
        zero(b(&mut a[..n])); ones(b(&mut c[1..])); seven(b(&mut d[..n])); wide(b(&mut e[1..])); given(b(&mut f[..n]), b(258)); println!("{a:?} {c:?} {d:?} {e:?} {f:?}");
        same(b(&mut d[1..])); given(b(&mut f[1..]), b(0)); println!("{d:?} {f:?} {}", counted(b(&mut f[..n])));
        let (mut g, mut h) = (vec![Byte(5); n + 1], vec![5u8; n + 2]); bytes(b(&mut g[1..]), b(200)); byte(b(&mut h[..n]), b(255)); println!("{g:?} {h:?}");
        low(b(&mut h[1..]), b(0x1234_5678)); by_step(b(&mut h)); println!("{h:?}");
        let (mut i, mut j) = (vec![Two(5, 6); n + 1], vec![true; n + 1]); one_field(b(&mut i)); println!("{i:?}"); pairs(b(&mut i[..n])); bools(b(&mut j[..n]), b(false)); println!("{i:?} {j:?}");
        let (mut k, mut l, mut m) = (vec!['x'; n + 1], vec![0.5; n + 1], vec![Some(Box::new(3u8)); n + 1]); chars(b(&mut k[..n])); floats(b(&mut l[..n])); none(b(&mut m[..n])); println!("{k:?} {l:?} {m:?}");
        let mut o = vec![[9u32; 5]; n + 1]; println!("{} {o:?}", rows(b(&mut o[..n])));
        let mut q: Vec<u32> = (0..n as u32 + 2).collect(); stops(b(&mut q), b(3)); println!("{q:?}"); back(b(&mut q[1..])); println!("{q:?}");
        let mut r = vec![7u32; n + 2]; let p = r.as_mut_ptr(); unsafe { let e = walk(b(p), b(p.add(n))); println!("{} {r:?}", e.offset_from(p)); let p = r.as_mut_ptr(); *p = 6; ahead(b(p), b(p.add(n))); println!("{r:?}"); }
        let mut s = vec![7u8; n + 1]; let p = s.as_mut_ptr(); unsafe { slow(b(p), b(p.add(n))); } println!("{s:?} {}", twice(b(&mut r[1..]), b(&mut s), b(9))); println!("{r:?} {s:?} {}", table(b(n + 4)));
    }
}
