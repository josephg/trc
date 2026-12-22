extern "C" { fn putchar(c: i32) -> i32; } fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); }
/// What is left after `k` items, twice: of a copy made there, then of the iterator itself.
fn t<I: Iterator<Item = i64> + Clone>(mut i: I, k: usize) { for _ in 0..k { i.next(); } let c = i.clone(); for x in c { num(x); pc(b' '); } pc(b'|'); for x in i { num(x); pc(b' '); } pc(b'\n'); }
fn main() {
    let a = [5i64, 2, 9, 4, 7, 1]; let b = [1i64, 2, 3];
    t(a.iter().copied(), 2); t(a.iter().rev().cloned(), 1); t(a.iter().map(|x| x * 2), 3); t(a.iter().filter(|x| **x > 3).copied(), 1); t(a.iter().filter_map(|x| if x % 2 == 0 { Some(x / 2) } else { None }), 1);
    t(a.iter().enumerate().map(|(i, x)| i as i64 * x), 2); t(a.iter().zip(b.iter()).map(|(x, y)| x * y), 1); t(a.iter().chain(b.iter()).copied(), 4); t(a.iter().chain(b.iter()).copied(), 7); t((0..9i64).skip(2).take(5), 2); t((0..9i64).take_while(|x| *x < 4), 1);
    let mut p = (3..=6i64).peekable(); p.peek(); t(p.clone(), 0); t(p, 1); t(b.iter().flat_map(|x| 0..*x), 2); t(a.into_iter(), 3); t(Some(4i64).into_iter(), 0); t((1i64..).take(4), 1); drops();
}
struct D(i64); impl Drop for D { fn drop(&mut self) { pc(b'~'); num(self.0); } } impl Clone for D { fn clone(&self) -> D { D(self.0 + 10) } }
fn drops() { let mut i = [D(1), D(2), D(3), D(4)].into_iter(); i.next(); i.next_back(); let mut c = i.clone(); pc(b'|'); c.next(); pc(b'|'); drop(i); pc(b'|'); }
