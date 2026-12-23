// flags: -O
// Fns that call themselves, through others and with growing chains of adapters, next to small ones that are taken in; elements by base and index.
fn even(n: u32) -> bool { if n == 0 { true } else { odd(n - 1) } }
fn odd(n: u32) -> bool { if n == 0 { false } else { even(n - 1) } }
fn a(n: u32) -> u32 { if n < 2 { n } else { b(n) + 1 } }
fn b(n: u32) -> u32 { c(n - 1) * 2 }
fn c(n: u32) -> u32 { a(n) + d(n) }
fn d(n: u32) -> u32 { n * 3 }
fn fact<T: Copy + std::ops::Mul<Output = T> + From<u8>>(x: T, n: u8) -> T { if n == 0 { T::from(1) } else { x * fact(x, n - 1) } }
struct Tree { l: Option<&'static Tree>, r: Option<&'static Tree>, v: u32 }
impl Tree { fn sum(&self) -> u32 { self.v + self.side(self.l) + self.side(self.r) } fn side(&self, t: Option<&Tree>) -> u32 { t.map_or(0, |t| t.sum()) } }
static T1: Tree = Tree { l: None, r: None, v: 3 }; static T2: Tree = Tree { l: Some(&T1), r: Some(&T1), v: 4 }; static T3: Tree = Tree { l: Some(&T2), r: None, v: 5 };
fn chain(v: &[u32]) -> u32 { v.iter().enumerate().filter(|(i, _)| i % 3 != 1).map(|(i, x)| x * i as u32).skip(1).step_by(2).zip(v.iter().rev()).map(|(a, b)| a + b).take_while(|x| *x < 1000).sum() }
fn kinds(k: usize) -> (u8, i8, u16, i16, u64, f32, f64, u128) {
    let mut a = [1u8; 9]; let mut b = [-2i8; 9]; let mut c = [300u16; 9]; let mut d = [-300i16; 9]; let mut e = [1u64 << 40; 9]; let mut f = [1.5f32; 9]; let mut g = [2.5f64; 9]; let mut h = [1u128 << 90; 9];
    a[k] = 255; b[k + 1] = -128; c[k] = 65535; d[k + 1] = -32768; e[k] = u64::MAX; f[k] = 0.0; g[k + 1] = -0.0; h[k] = 7; e[k + 1] = 1 << 31; e[k + 2] = 0;
    a[k + 1] += a[k] / 2; b[k] = b[k + 1] / 2; c[k + 1] ^= c[k]; d[k] = d[k + 1] / 2; f[k + 1] += f[k]; g[k] *= g[k + 1]; h[k + 1] += h[k];
    (a[k + 1], b[k], c[k + 1], d[k], e[k] ^ e[k + 1] ^ e[k + 2], f[k + 1], 1.0 / g[k], h[k + 1])
}
fn main() {
    println!("{} {} {} {} {}", even(10), odd(7), a(6), fact(2u64, 20), fact(1.5f64, 3)); println!("{} {}", T3.sum(), chain(&[5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]));
    println!("{:?} {:?}", kinds(0), kinds(6));
}
