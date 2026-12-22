// Supervisor's own program: widths, layouts, closures, Drop, traits, slices, calls with many arguments, checked arithmetic, consts.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; fn free(p: *mut u8); }
fn ch(c: u8) { unsafe { putchar(c as i32); } }
fn num(mut v: i64) { if v < 0 { ch(b'-'); if v == i64::MIN { v += 1; } v = -v; } let mut b = [0u8; 20]; let mut n = 0; loop { b[n] = b'0' + (v % 10) as u8; v /= 10; n += 1; if v == 0 { break; } } while n > 0 { n -= 1; ch(b[n]); } ch(b' '); }
struct Big { a: u8, p: *const u8, s: &'static [u16], c: u64, d: (u8, usize), e: Option2<usize> }
enum Option2<T> { No, Yes(T) }
const SZ: usize = core::mem::size_of::<Big>() + 3;
static TAB: [&[u8]; 3] = [b"ab", b"", b"xyz"];
trait Shape { const K: i64; fn area(&self, k: i64) -> i64 { k * Self::K } }
struct Sq(i64); struct Ci { r: i64, pad: [i64; 4] }
impl Shape for Sq { const K: i64 = 3; fn area(&self, k: i64) -> i64 { self.0 * self.0 + k } }
impl Shape for Ci { const K: i64 = -7; }
fn many(a: i8, b: u64, c: i32, d: u16, e: i64, f: &[i32], g: usize, h: u8, i: i64, j: (i64, i64, i64), k: u32) -> (i64, u64, i32) { (a as i64 + e * i - j.1 + f[g] as i64, b ^ (d as u64) << 40 | h as u64, c - k as i32) }
struct Buf { p: *mut u8, n: usize, id: u8 }
impl Drop for Buf { fn drop(&mut self) { ch(b'~'); ch(self.id); ch(b' '); unsafe { free(self.p); } } }
fn buf(id: u8, n: usize) -> Buf { let p = unsafe { malloc(n) }; let mut i = 0; while i < n { unsafe { p.add(i).write((i * 7) as u8); } i += 1; } Buf { p, n, id } }
fn apply<F: FnMut(i64) -> i64>(mut f: F, n: i64) -> i64 { let mut t = 0; for i in 0..n { t += f(i); } t }
fn total<T: Shape>(l: &[T]) -> i64 { let mut t = 0; for i in 0..l.len() { t += l[i].area(i as i64 + 1); } t }
fn main() {
    num(SZ as i64); num(core::mem::size_of::<usize>() as i64); num(core::mem::size_of::<&[u8]>() as i64);
    let b = Big { a: 9, p: &TAB[2][0] as *const u8, s: &[500, 60000], c: 1 << 63, d: (4, 5), e: Option2::Yes(77) };
    num(b.a as i64 + unsafe { *b.p.add(1) } as i64 + b.s[1] as i64 + (b.c >> 60) as i64 + b.d.1 as i64); match b.e { Option2::Yes(x) => num(x as i64), Option2::No => num(-1) }
    let r = many(-100, 0xdead_beef_0123, -5, 65535, -3_000_000_000, &[1, -2, i32::MIN], 2, 255, 3, (1, i64::MAX / 2, 3), 4_000_000_000 / 2);
    num(r.0); num((r.1 >> 8) as i64); num(r.2 as i64); ch(b'\n');
    num(total(&[Sq(3), Sq(-9)])); num(total(&[Ci { r: 1, pad: [0; 4] }, Ci { r: 2, pad: [1; 4] }]));
    let mut hits = 0u16; let base = buf(b'A', 300);
    num(apply(|i| { hits += 1; unsafe { *base.p.add(i as usize * 13 % base.n) as i64 } }, 50)); num(hits as i64);
    { let x = buf(b'B', 10); let y = if hits > 3 { x } else { buf(b'C', 1) }; num(y.n as i64); }
    num(-17i64 / 5); num(-17 % 5); num((200u8 as i8) as i64); num((-1i32) as u32 as i64); num(((1u64 << 35) as u32) as i64); num((3_000_000_000u32 as i32 >> 3) as i64); num((-9i16 as u16 >> 2) as i64); num((i64::MIN / 3 * 2) >> 7);
    num(usize::MAX.wrapping_mul(3) as i64); num((usize::MAX >> 5) as i64); ch(b'\n');
    let mut h = 0xcbf2_9ce4_8422_2325u64; for i in 0..TAB.len() { for j in 0..TAB[i].len() { h = (h ^ TAB[i][j] as u64).wrapping_mul(0x100_0000_01b3); } } num((h >> 1) as i64);
    let z = [i64::MAX, 2]; let k = hits as usize - 49; let last = buf(b'Z', 3); num(last.n as i64); num(z[0] * z[k]);
}
