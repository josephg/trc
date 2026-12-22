// A reference to something that only a later statement shows to be a `str` or a slice.
use std::mem::{align_of_val, size_of_val};
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: usize) { if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn show(n: usize) { num(n); unsafe { putchar(10); } }

fn text() {
    let mut o = None;
    let mut i = 0;
    while i < 2 {
        if let Some(r) = o { let q = r; let z: &_ = q; show(size_of_val(z)); show(align_of_val(z)); }
        o = Some("xyz");
        i += 1;
    }
}
fn slice(a: &[u32]) {
    let mut o = None;
    let mut i = 0;
    while i < 3 {
        if let Some((k, r)) = o { let q = (r, k); show(size_of_val(q.0) + i); show(align_of_val(q.0)); let _: u8 = q.1; }
        o = Some((7u8, a));
        i += 1;
    }
}
// Fat in one variable, thin in the other.
fn both() {
    let (mut o, mut p) = (None, None);
    let mut i = 0;
    while i < 2 {
        if let (Some(r), Some(s)) = (o, p) { let (a, b) = (s, r); show(size_of_val(a)); show(size_of_val(b)); }
        o = Some("abcde");
        p = Some(&9u64);
        i += 1;
    }
}
fn closures() {
    let f = |x: &_| size_of_val(x);
    show(f("abcd"));
    let g = |x: &_, y: &_| size_of_val(x) * 10 + size_of_val(y);
    show(g(&1u16, &[1u16, 2, 3][..]));
    let h = |x| { let y: &_ = x; size_of_val(y) };
    show(h("ab"));
}
fn exclusive(a: &mut [u16]) {
    let mut o = None;
    let mut i = 0;
    let mut a = Some(a);
    while i < 2 {
        if let Some(r) = o { let q: &mut _ = r; show(size_of_val(q)); o = None; }
        if let Some(x) = a.take() { o = Some(x); }
        i += 1;
    }
}
fn open<T>(a: &[T]) {
    let mut o = None;
    let mut i = 0;
    while i < 2 {
        if let Some(r) = o { let q: &_ = r; show(size_of_val(q)); }
        o = Some(a);
        i += 1;
    }
}
// With a local that changes while an operand refers to it, and a guess: the body is read again for these too.
fn mixed() {
    let mut n = 1;
    let mut o = None;
    let mut v = None.unwrap_or(0);
    while n < 4 {
        let m = n + { n += 1; n };
        if let Some(r) = o { let q: &_ = r; show(size_of_val(q) + m); }
        o = Some("hello");
        v = v + 1u8;
    }
    show(v as usize);
}
fn main() {
    text();
    slice(&[1, 2, 3]);
    both();
    closures();
    exclusive(&mut [1, 2, 3, 4]);
    open(&[1u8, 2]);
    open(&[1u64, 2]);
    mixed();
}
