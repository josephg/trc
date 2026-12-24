// An element of a slice or array can be copied out, also where a range of it is used elsewhere in the fn.
use std::mem::MaybeUninit;
#[derive(Clone, Copy)]
struct W(u8);
fn f(buf: &mut [MaybeUninit<u8>], c: usize, o: usize, n: usize) {
    match o { 1 => { let e = buf[c - 1]; buf[c..][..n].fill(e); } _ => { for i in 0..n { buf[c + i] = buf[c - o + i]; } } }
}
fn g<const N: usize>(a: [W; N]) -> u8 {
    let mut s = 0;
    for x in a[..N].iter().zip(&a[1..]) { s += x.0.0; }
    for i in 0..N { let w = a[i]; s += w.0; }
    s
}
fn main() {
    let mut w = [MaybeUninit::new(1u8); 8];
    f(&mut w, 3, 2, 2);
    println!("{} {}", w.len(), g([W(1), W(2), W(3)]));
}
