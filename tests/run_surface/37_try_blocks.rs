#![feature(try_blocks, try_blocks_heterogeneous)]
// `try { .. }` for `Option` and `Result`: what `?` leaves, types, drops.
extern "C" { fn putchar(c: i32) -> i32; }
fn put(b: &[u8]) { for i in 0..b.len() { unsafe { putchar(b[i] as i32); } } }
fn num(n: i64) { if n < 0 { put(b"-"); return num(-n); } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
struct D(i64);
impl Drop for D { fn drop(&mut self) { put(b"~"); num(self.0); put(b" "); } }
impl D { fn get(&self) -> Option<i64> { if self.0 < 0 { None } else { Some(self.0) } } }
#[derive(Debug, PartialEq, Clone, Copy)] struct A(i64);
#[derive(Debug, PartialEq, Clone, Copy)] enum B { A(A), X }
impl From<A> for B { fn from(a: A) -> B { B::A(a) } }
fn a(n: i64) -> Result<i64, A> { if n < 0 { Err(A(n)) } else { Ok(n * 2) } }
fn o(l: &str, x: Option<i64>) { put(l.as_bytes()); match x { Some(n) => num(n), None => put(b"none") } put(b"\n"); }
fn r(l: &str, x: Result<i64, A>) { put(l.as_bytes()); match x { Ok(n) => num(n), Err(A(n)) => { put(b"E"); num(n) } } put(b"\n"); }

fn sum(l: &[i64], i: usize, j: usize) -> i64 { try { l.get(i)? + l.get(j)? }.unwrap_or(-7) }
fn outer(n: i64) -> Option<i64> {
    // `return` leaves the fn, `?` in a closure the closure, and `?` behind the block the fn.
    let x: Option<i64> = try { if n == 5 { return Some(55); } D(n).get()? + 1 };
    if n == 6 { x?; }
    let f = |n: i64| -> Option<i64> { D(n).get()?; Some(1) };
    let y: Option<i64> = try { f(n); 3 };
    Some(x? + y?)
}
fn drops(n: i64) -> Result<i64, A> {
    let _p = D(1);
    let v: Result<D, A> = try {
        let _q = D(2);
        let k = a(n)?;
        let _r = D(3);
        if k > 10 { a(-k)?; }
        D(100 + k)
    };
    put(b"| ");
    let t: Option<i64> = try { D(7).get()? + D(n).get()? };
    o(" t ", t);
    Ok(v?.0)
}
fn loops() -> i64 {
    let mut n = 0;
    let mut k = -3;
    loop {
        k += 1;
        // `break` and `continue` without a label mean the loop.
        let x: Option<i64> = try { if k == 1 { continue; } if k == 4 { break; } D(k).get()? };
        n = n * 10 + x.unwrap_or(9);
    }
    'a: for i in 0..3i64 { for j in 0..3i64 { let _: Option<()> = try { if i == j { continue 'a; } D(i - j).get()?; n += 100; }; } }
    n
}
fn main() {
    o("a ", try { 5 }); o("b ", try { None::<u8>?; 5 }); o("c ", try { Some(3)? * Some(4)? });
    r("d ", try { a(1)? + a(2)? }); r("e ", try { a(1)? + a(-2)? });
    let e: Option<()> = try {}; assert!(e == Some(()));
    let e: Option<_> = try { let x = 5u8; x }; assert!(e == Some(5));
    // Found out by the first `?`.
    let x = try { let v = a(4)?; (v, true) }; assert!(x == Ok((8, true)));
    match try { a(-1)?; a(2)? } { Ok(_) => put(b"ok\n"), Err(e) => { assert!(e == A(-1)); put(b"err\n"); } }
    // Errors are converted only with a type.
    let y = try bikeshed Result<i64, B> { a(1)?; Err(B::X)?; a(-9)? }; assert!(y == Err(B::X));
    let y = try bikeshed Result<_, B> { a(-9)?; 1u8 }; assert!(y == Err(B::A(A(-9))));
    // Within each other.
    let z: Option<i64> = try { let i: Option<i64> = try { D(-1).get()?; 1 }; let j = try { Some(20)? }.unwrap_or(0); i.unwrap_or(3) + j + try bikeshed Option<i64> { 1 }? };
    o("z ", z);
    num(sum(&[1, 2, 3], 0, 2)); put(b" "); num(sum(&[1, 2, 3], 0, 9)); put(b"\n");
    let mut n = -1; while n < 7 { o(" outer ", outer(n)); n += 1; }
    r("\n", drops(1)); r("\n", drops(6)); r("\n", drops(-1));
    o(" loops ", Some(loops()));
    let big: Result<[i64; 5], A> = try { [a(1)?, 2, 3, 4, a(5)?] }; assert!(matches!(big, Ok([2, .., 10])));
    let s: Option<&[u8]> = try { &b"abcd"[1..3] }; assert!(s.unwrap()[1] == b'c');
    let w: Option<u128> = try { Some(1u128 << 100)? + 1 }; assert!(w == Some((1 << 100) + 1));
    let never: Option<u8> = try { None?; loop {} }; assert!(never.is_none());
    if let Some(3) = (try { Some(3)? }) { let _ = try { D(8).get()?; }; let v = match n { 7 => try { D(9).get()?; } _ => None }; assert!(v == Some(())); put(b"\n"); }
}
