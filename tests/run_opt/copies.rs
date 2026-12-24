// Loops that copy or fill by an index, also where the two overlap, at every distance; tests/unwind/copies.rs has those that run out of bounds.
use std::hint::black_box as b;

#[inline(never)] unsafe fn raw<T: Copy>(s: *const T, d: *mut T, n: usize) { unsafe { let mut i = 0; while i < n { d.add(i).write_unaligned(s.add(i).read_unaligned()); i += 1; } } }
#[inline(never)] unsafe fn plain<T: Copy>(s: *const T, d: *mut T, n: usize) { unsafe { for i in 0..n { *d.add(i) = *s.add(i); } } }
#[inline(never)] fn index(s: &[u32], d: &mut [u32], n: usize) { for i in 0..n { d[i] = s[i]; } }
#[inline(never)] fn all(s: &[u16], d: &mut [u16]) { for i in 0..s.len() { d[i] = s[i]; } }
#[inline(never)] fn from(s: &[u64], d: &mut [u64], a: usize, n: usize) { for i in a..n { d[i] = s[i]; } }
#[inline(never)] fn zip(s: &[u8], d: &mut [u8]) { for (x, y) in d.iter_mut().zip(s) { *x = *y; } }
#[inline(never)] fn floats(s: &[f64], d: &mut [f64]) { for (x, y) in d.iter_mut().zip(s) { *x = *y; } }
#[inline(never)] fn fill(d: &mut [u32], n: usize) { for i in 0..n { d[i] = 0; } }
#[inline(never)] fn fill_byte(d: &mut [u8], x: u8, a: usize) { for i in a..d.len() { d[i] = x; } }
#[inline(never)] fn not_same(d: &mut [u32], n: usize) { for i in 0..n { d[i] = 7; } }
#[inline(never)] fn known(s: &[u32; 40]) -> [u32; 40] { let mut d = [1; 40]; for i in 0..40 { d[i] = s[i]; } d }
#[inline(never)] fn few(s: &[u32; 5]) -> [u32; 5] { let mut d = [1; 5]; for i in 0..5 { d[i] = s[i]; } d }
#[inline(never)] fn more(s: &[u32], d: &mut [u32]) -> u32 { let mut n = 0; for i in 0..s.len() { d[i] = s[i]; n += s[i]; } n }
#[inline(never)] fn other(s: &[u32], d: &mut [u64]) { for i in 0..s.len() { d[i] = s[i] as u64; } }
#[inline(never)] fn signed(s: &[i32], d: &mut [i32], n: i32) { for i in 0..n { d[i as usize] = s[i as usize]; } }
#[inline(never)] fn grid(s: &[[u8; 20]], d: &mut [[u8; 20]]) { for i in 0..s.len() { for j in 0..20 { d[i][j] = s[i][j]; } } }
#[inline(never)] fn after(s: &[u32], d: &mut [u32], n: usize) -> usize { let mut i = 0; while i < n { d[i] = s[i]; i += 1; } i }
#[inline(never)] fn once(s: &[u32], d: &mut [u32], a: usize, n: usize) -> usize { let mut i = a; loop { d[i] = s[i]; i += 1; if i < n { continue; } break; } i }
#[inline(never)] unsafe fn volatile(s: *const u8, d: *mut u8, n: usize) { unsafe { for i in 0..n { d.add(i).write_volatile(s.add(i).read_volatile()); } } }

const fn made(s: &[u8; 30]) -> [u8; 30] { let mut d = [9; 30]; let mut i = 0; while i < 30 { d[i] = s[i]; i += 1; } let mut i = 10; while i < 20 { d[i] = 0; i += 1; } d }
const MADE: [u8; 30] = made(&[3; 30]);

/// Distances in bytes from -40 to 40, for 0 to 33 elements.
fn overlaps<T: Copy>(f: unsafe fn(*const T, *mut T, usize), step: usize) -> u64 {
    let (z, mut h) = (size_of::<T>(), 0u64);
    for n in [0, 1, 2, 7, 8, 9, 15, 16, 31, 33] {
        for at in (0..=80).step_by(step) {
            let mut m: Vec<u64> = vec![0; 100]; let p = m.as_mut_ptr() as *mut u8;
            for i in 0..800 { unsafe { *p.add(i) = (i * 7 + i / 256) as u8; } }
            unsafe { f(b(p.add(40)) as *const T, b(p.add(at)) as *mut T, b(n)); }
            for i in 0..800 { h = h.wrapping_mul(31).wrapping_add(unsafe { *p.add(i) } as u64); }
            if at == 40 + z && n == 9 { println!("{z}: {:?}", unsafe { std::slice::from_raw_parts(p.add(38), 24) }); }
        }
    }
    h
}
fn tried<T: Clone + std::fmt::Debug>(d: &[T], f: impl FnOnce(&mut [T])) { let mut d = d.to_vec(); f(&mut d); println!("{d:?}"); }

fn main() {
    println!("{:x} {:x} {:x} {:x}", overlaps::<u8>(raw, 1), overlaps::<u16>(raw, 1), overlaps::<u32>(raw, 1), overlaps::<u64>(raw, 1));
    println!("{:x} {:x} {:x} {:x} {:x}", overlaps::<u8>(plain, 1), overlaps::<u16>(plain, 2), overlaps::<u32>(plain, 4), overlaps::<u64>(plain, 8), overlaps::<u8>(volatile, 1));
    let s: Vec<u32> = (1..=30).collect(); let l: Vec<u64> = (1..=30).collect(); let c: Vec<u8> = (1..=30).collect();
    for n in [0, 1, 7, 8, 9, 20] {
        tried(&[0; 20], |d| index(b(&s), d, b(n))); tried(&[0; 20], |d| all(b(&[5; 30][..n]), d)); tried(&[0; 20], |d| zip(b(&c[..n]), d)); tried(&[0.5; 20], |d| floats(b(&[1.5; 30][..n]), d));
        tried(&[5; 20], |d| fill(d, b(n))); tried(&[5; 20], |d| fill_byte(d, b(8), b(n))); tried(&[5; 20], |d| not_same(d, b(n))); tried(&[0; 20], |d| println!("{}", more(b(&s[..n]), d)));
        tried(&[0; 20], |d| other(b(&s[..n]), d)); tried(&[0; 20], |d| signed(b(&[3; 30]), d, b(n as i32))); tried(&[0; 20], |d| println!("{}", after(b(&s), d, b(n)))); tried(&[0; 20], |d| from(b(&l), d, b(5), b(n)));
        for a in [0, 3, 19] { tried(&[0; 20], |d| println!("{}", once(b(&s), d, b(a), b(n)))); }
    }
    println!("{:?} {:?} {MADE:?} {:?}", known(b(&[6; 40])), few(b(&[6; 5])), made(b(&[4; 30])));
    let mut g = [[0u8; 20]; 3]; grid(b(&[[1; 20], [2; 20], [3; 20]]), b(&mut g)); println!("{g:?}");
}
