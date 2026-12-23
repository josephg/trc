#![allow(unused)]
// What a closure names as a value is captured, even if nothing comes of it: `x;`, `let y = r;` and bindings that nobody reads.
use std::mem::size_of_val as z;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(a: [usize; 6]) { for x in a { unsafe { if x > 9 { putchar(48 + (x / 10) as i32); } putchar(48 + (x % 10) as i32); putchar(32); } } unsafe { putchar(10); } }
#[derive(Clone, Copy)] struct S<'a> { a: &'a u64, b: u32, c: &'a str }
struct N(u8);
fn g<T: Copy>(t: T, r: &T) { p([z(&|| { t; }), z(&move || { let y = t; }), z(&move || { let y = r; }), z(&|| { let y = r; }), z(&move || { r; }), z(&move || { *r; })]); }
fn main() {
    let x = 5u64; let r = &x; let mut m = 7u8; let s = S { a: r, b: 1, c: "ab" }; let n = N(1); let t = (1u8, 2u16, r); let f: fn(u8) = |_| {};
    p([z(&|| { let y = x; }), z(&move || { let y = x; }), z(&move || { let y = r; }), z(&|| { let y = r; }), z(&|| { x; }), z(&move || { x; })]);
    p([z(&|| { r; }), z(&move || { *r; }), z(&move || { s.c; }), z(&|| { s.b; }), z(&move || { let y = s.a; }), z(&move || { let S { c, .. } = s; })]);
    p([z(&|| { let _ = x; }), z(&|| { let (a, _, _) = t; }), z(&move || { let (_, _, c) = t; }), z(&move || { let y = s; }), z(&|| { _ = r; }), z(&move || { f; })]);
    p([z(&move || { match r { q => {} } }), z(&move || { match t { (_, _, q) => {} } }), z(&move || { if let q = s.c {} }), z(&move || { let (q, w) = (r, t.0); }), z(&|| { n.0; }), z(&|| { let k = n; })]);
    p([z(&|| { let q = &mut m; }), z(&move || { let (q) = r; }), z(&move || { let q; q = r; }), z(&move || { let ref q = r; }), z(&move || { &r; }), z(&move || { (r); })]);
    g(3u32, &4); g((r, 1u8), &(r, 2)); g("abc", &"d");
}
