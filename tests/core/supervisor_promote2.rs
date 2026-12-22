extern "C" { fn putchar(c: i32) -> i32; } fn num(n: usize) { if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); putchar(32); } }
struct D(u8); impl Drop for D { fn drop(&mut self) { num(self.0 as usize); } } const E: [u32; 3] = [1, 2, 3]; const T: (u8, [u8; 2]) = (1, [2, 3]);
fn a() -> &'static [u32] { let [ref x, ..] = [1u32, 2]; let _ = x; &E[1..] } fn b(n: u32) -> u32 { let mut s = 0; for x in [n, n + 1].iter() { s += x; } for x in &mut [n, 1] { *x += 1; s += *x; } s }
fn swap() -> u32 { let k = &mut E; k.swap(0, 2); let j = E; k[0] * 10 + j[0] } fn it() -> usize { E.iter_mut().map(|x| { *x += 1; *x as usize }).sum() }
fn main() { for x in a() { num(*x as usize); } num(b(4) as usize); num(swap() as usize); num(swap() as usize); num(it()); num(it()); { let r = &[D(1), D(2)][..]; num(r.len()); [D(3)].iter().count(); num(8); } T.1.reverse(); num(T.1[0] as usize); let ref mut z = 5; *z += 1; num(*z as usize); let f = |n| move |m: usize| n + m; num(f(1)(2)); }
