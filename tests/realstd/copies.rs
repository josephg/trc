// Copies, fills and comparisons of bytes: of one value, of none, of many, that overlap in both directions, at odd addresses, of types with padding or without a size, and in constants.
use std::ptr;
#[derive(Clone, Copy, PartialEq, Debug)] struct P(u8, u32, [u16; 3]);
const C: [u16; 6] = { let mut a = [1u16, 2, 3, 4, 5, 6]; unsafe { ptr::copy(a.as_ptr(), a.as_mut_ptr().add(2), 4); ptr::copy(a.as_ptr().add(1), a.as_mut_ptr(), 1); } a };
const D: [&str; 2] = { let s = ["x", "yz"]; let mut d = ["", ""]; unsafe { ptr::copy_nonoverlapping(s.as_ptr(), d.as_mut_ptr(), 2); } d };
const Z: u32 = { let mut x = 7u32; unsafe { ptr::write_bytes(&mut x, 1, 1); } x };
fn main() {
    let v: Vec<u8> = (0..100).collect();
    for n in [0usize, 1, 2, 3, 7, 8, 15, 16, 17, 33, 64] { for (from, to) in [(0usize, 5usize), (5, 0), (3, 3), (1, 34)] {
        let mut a = v.clone(); let mut b = v.clone(); a.copy_within(from..from + n, to); let t: Vec<u8> = v[from..from + n].to_vec(); for i in 0..n { b[to + i] = t[i]; } assert_eq!(a, b, "{n} {from} {to}");
        let mut a = v.clone(); a[to..to + n].fill(9); assert_eq!(a.iter().filter(|x| **x == 9).count(), n + ((9 < to || 9 >= to + n) as usize));
        assert_eq!(v[from..from + n].cmp(&v[to..to + n]), from.cmp(&to).max(if n == 0 { std::cmp::Ordering::Equal } else { from.cmp(&to) }).min(if n == 0 { std::cmp::Ordering::Equal } else { from.cmp(&to) }));
    } }
    let a = [P(1, 2, [3; 3]), P(4, 5, [6; 3]), P(7, 8, [9; 3])]; let mut b = [P(0, 0, [0; 3]); 3];
    unsafe { ptr::copy_nonoverlapping(&a[1], &mut b[2], 1); ptr::copy_nonoverlapping(a.as_ptr(), b.as_mut_ptr(), 2); ptr::copy(&b[0], &mut b[0], 1); ptr::copy_nonoverlapping(a.as_ptr(), b.as_mut_ptr(), 0); } println!("{b:?}");
    let u = [(), ()]; let mut w = [(), ()]; unsafe { ptr::copy_nonoverlapping(u.as_ptr(), w.as_mut_ptr(), 1); ptr::copy(u.as_ptr(), w.as_mut_ptr(), 2); } println!("{w:?}");
    let s = [String::from("a"), String::from("bc")]; let mut t: Vec<String> = Vec::with_capacity(2); unsafe { ptr::copy_nonoverlapping(s.as_ptr(), t.as_mut_ptr(), 2); t.set_len(2); std::mem::forget(s); } println!("{t:?}");
    println!("{C:?} {D:?} {Z:#x} {:?}", b"abc\xff".cmp(b"abc\x01")); let mut l = vec![3u64, 1, 2]; l.sort(); l.rotate_left(1); l.swap(0, 2); println!("{l:?} {}", [1u8, 2] == [1u8, 2]);
    let mut big = [0u128; 9]; unsafe { ptr::write_bytes(big.as_mut_ptr().add(1), 0xab, 7); } println!("{:x} {:x} {:x}", big[0], big[7], big[8]);
}
