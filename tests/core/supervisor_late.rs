use std::mem::size_of_val; extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: usize) { if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: usize) { num(n); pc(b' '); }
struct P<T>(T, u8); fn id<T>(t: T) -> T { t } fn mk(n: u8) -> impl Fn(&'static str) -> usize { move |s| s.len() + n as usize } fn hid(v: &'static [u16]) -> impl Copy + Into<Option<&'static [u16]>> { v } enum E<T> { X(T), Y }
fn main() {
    let mut a = None; for i in 0..3 { if let Some(r) = a { let P(q, _) = P(r, 1); let z = &q; out(size_of_val(*z)); } a = Some(if i == 0 { "four" } else { "sixsix" }); } pc(b'\n');
    let f = |x: &_| size_of_val(x); out(f("abcd")); let g = |x: &_, y: &_| { let t = (x, y); (size_of_val(t.0), size_of_val(t.1)) }; let (p, q) = g(&[1u16, 2, 3][..], &7u32); out(p); out(q); pc(b'\n');
    let mut e = E::Y; let mut n = 0; loop { match e { E::X(r) => { let c = || { let k = id(r); size_of_val(k) }; out(c()); break; } E::Y => { n += 1; } } let v: &[u8] = b"hello"; e = E::X(v); } out(n);
    let mut l = [None, None]; if let [Some(x), _] = l { let y = x; out(size_of_val(y)); } l[1] = Some("abc"); if let [None, Some(x)] = l { let y = [x, x]; out(size_of_val(y[1])); } pc(b'\n');
    out(mk(3)("ab")); let h: Option<&[u16]> = hid(&[1, 2]).into(); out(size_of_val(h.unwrap())); let mut w = 0i128; let mut o = None; while w < 1 << 70 { if let Some((s, k)) = o { w += k; let s2 = s; out(size_of_val(s2)); } o = Some(("xyz", 1 << 69)); } out((w >> 69) as usize); let mut m = None; let mut buf = [1u8, 2, 3]; if let Some(r) = &mut m { let r2: &mut &mut _ = r; out(size_of_val(&**r2)); } m = Some(&mut buf[1..]); out(m.unwrap().len()); pc(b'\n');
}
