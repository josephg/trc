use std::mem::offset_of; extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: i64) { num(n); pc(b' '); }
struct D(i64); impl Drop for D { fn drop(&mut self) { pc(b'~'); out(self.0); } } impl D { fn get(&self) -> Option<i64> { if self.0 > 0 { Some(self.0) } else { None } } fn r(&self) -> &i64 { &self.0 } }
#[derive(Default, PartialEq, Clone, Copy)] enum M { A, #[default] B, C } #[derive(Default)] struct Df<T> { a: T, m: M, o: Option<T> } #[repr(C)] struct L { a: u8, b: (u8, u32), c: [u16; 3], d: Inn } #[repr(C)] struct Inn { x: u8, y: u64 } struct G<T>(u8, T); fn off<T>() -> usize { offset_of!(G<T>, 1) - offset_of!(G<T>, 1) + offset_of!(L, d.y) }
fn lab(n: i64) -> i64 { let _g = D(n * 100); let r = 'a: { let _d = D(n); if n == 1 { break 'a 10; } 'b: { let _e = D(n * 10); if n == 2 { break 'b; } if n == 3 { break 'a 30; } loop { if n == 4 { break 'a 40; } break 'b; } } pc(b'.'); 50 }; r + 1 }
fn tail() -> i64 { let d = D(7); *D(8).r() + d.0 } fn el(n: i64) { if let Some(x) = D(n).get() { pc(b'y'); out(x); } else { pc(b'n'); } pc(b'|'); }
fn g(o: Option<i64>, k: i64) -> i64 { match o { Some(x) if let Some(y) = D(x - k).get() => { pc(b'g'); y } Some(x) if x == 2 => 20, Some(_) => 30, None if k > 5 => 40, _ => 50 } }
fn main() {
    for n in 1..6 { out(lab(n)); pc(b'\n'); } out(tail()); pc(b'\n'); el(3); el(-3); while let Some(x) = D(0).get() { out(x); } pc(b'\n'); for (o, k) in [(Some(5), 1), (Some(2), 2), (Some(1), 9), (None, 9), (None, 1)] { out(g(o, k)); } pc(b'\n');
    let d: Df<i32> = Default::default(); out((d.m == M::B) as i64 + d.a as i64 + d.o.is_none() as i64); out(offset_of!(L, b) as i64); out(offset_of!(L, c) as i64); out(off::<u64>() as i64); const O: usize = offset_of!(Inn, y); out(O as i64); { let x = 'x: { &D(5) }; pc(b'k'); out(x.0); } pc(b'\n');
}
