extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: i64) { num(n); pc(b' '); }
const K: [u8; 4] = [1, 2, 3, 4]; #[derive(Clone, Copy)] struct P { a: u32, b: [u16; 3] } const Q: P = P { a: 7, b: [1, 2, 3] };
fn it() -> std::slice::Iter<'static, i32> { [10, 20, 30].iter() } fn sl() -> &'static [i32] { let r: &[i32] = &[5, 6, 7]; r } fn rf() -> &'static i32 { let ref x = 5; x } fn first() -> Option<&'static i32> { [41, 42].first() } fn cs() -> &'static [u8] { &K[1..] } fn fld() -> &'static u16 { &Q.b[1] } fn neg() -> &'static i64 { &-(3 * 4) } fn opt() -> &'static Option<u8> { &Some(9) }
fn mess(n: i64) -> i64 { let a = [n; 64]; let mut s = 0; for x in a { s += x; } s }
fn main() {
    let (a, b, c, d, e, f, g, h) = (it(), sl(), rf(), first(), cs(), fld(), neg(), opt()); out(mess(3));
    for x in a { out(*x as i64); } for x in b { out(*x as i64); } out(*c as i64); out(*d.unwrap() as i64); for x in e { out(*x as i64); } out(*f as i64); out(*g); out(h.unwrap() as i64); pc(b'\n');
    for _ in 0..2 { let m = &mut K[..]; m[0] += 5; out(m[0] as i64); let n = &mut K; n[1] += 1; out(n[1] as i64); let q = &mut Q; q.a += 1; q.b[0] += 1; out(q.a as i64 + q.b[0] as i64); let s = &mut Q.b[1..]; s[0] = 9; out(s[0] as i64); K.reverse(); out(K[0] as i64 + Q.b[1] as i64); } pc(b'\n');
}
