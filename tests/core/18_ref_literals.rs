extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
fn o(x: i64) { let mut n = x; if n < 0 { p(b'-'); n = -n; } let mut d = 1; while n / d >= 10 { d *= 10; } while d > 0 { p(b'0' + (n / d % 10) as u8); d /= 10; } p(10); }
fn b(x: u8) { o(x as i64); }
fn main() {
    let a = &1; let c = &2; o(a * 10 + c);
    let a = &3; let c = 4; o(a - c); let a = 3; let c = &40; o(a - c);
    let a = &200; let y: u8 = a / 3; b(y); let a = &200; let z = a >> 1; b(z); let s = &3; b(1u8 << s); let q = &1; b(q << 2u64);
    let k: i64 = 1 << 40; let m = &5; o(&k + m); o(m * &k); o(&k % &7); o(*m);
    let mut t = 5; t += &6; o(t); let mut t = 5i64; t *= &6; o(t); let f = &2; let mut u = 9; u -= f; b(u); let mut w = &7; let mut e = 1; e <<= w; w = &3; o(e | w); let v = &6 & &3; b(v); let v = &6 ^ 3 | &8; o(v);
    let l = [1, 2, 3]; let mut sum = 0; for x in l.iter() { sum += x; } b(sum); let mut sum = 0; for x in &l { sum = sum + x * x; } b(sum);
    let g = |x: &i64| x * 2; o(g(&4)); let r = &&1; o(*r + 1); o(**r - &5);
}
