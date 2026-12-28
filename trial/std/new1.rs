// What core/body's format has beyond the old lab's: floats, 128 bits, raw pointers, constants with arguments, statics, texts of bytes.
use std::fmt::Debug;
const LIMIT: f64 = 2.5; const BIG: u128 = 1 << 100; const TABLE: [i32; 4] = [3, 1, -4, 1]; const NAME: &str = "name";
static COUNT: i32 = 7; static mut TOTAL: u64 = 0; static WORDS: [&str; 2] = ["one", "two"];
trait Size { const N: usize; const F: f32 = 1.5; fn n(&self) -> usize { Self::N } }
struct A; struct B<T>(T); impl Size for A { const N: usize = 3; } impl<T: Copy> Size for B<T> { const N: usize = size_of::<T>() + 1; const F: f32 = -0.25; }
struct Buf<const N: usize>([u8; N]); impl<const N: usize> Buf<N> { const LAST: usize = N - 1; fn sum(&self) -> u32 { let mut s = 0; let mut i = 0; while i < N { s += self.0[i] as u32; i += 1; } s } fn last(&self) -> u8 { self.0[Self::LAST] } }
fn flag<const ON: bool, const C: char>() -> (bool, char) { (ON, C) }
fn floats(a: f64, b: f32) -> f64 { let mut x = a * 2.0 - 1e-3; x /= LIMIT; if b < 0.5 && !(a >= 3_0.0) { x = -x; } x += b as f64 % 0.3; x.sqrt().max(-1.0) + (a as f32 + 1.5f32) as f64 }
fn casts(x: f64) -> (i32, u8, i64, f32, u128) { (x as i32, x as u8, -x as i64, x as f32, x as u128) }
fn wide(a: u128, b: i128) -> (u128, i128, bool, u64) { let mut c = a.wrapping_mul(BIG) ^ (b as u128); c >>= 3u8; c |= 1 << 127; let d = -b / 3 + (a as i128 % 1000); (c, d, a > b as u128, (c >> 64) as u64) }
fn arms(x: i128) -> u8 { match x { -5 => 1, 0..=9 => 2, 170141183460469231731687303715884105727 => 3, _ => 4 } }
fn raw(v: &mut [i32; 4]) -> i32 { let p = v.as_mut_ptr(); let q: *const i32 = p; unsafe { *p.add(1) += 10; *p = *q.add(1) * 2; let r = &raw const v[2]; *r + *q } }
fn swap<T>(a: *mut T, b: *mut T) { unsafe { let t = a.read(); a.write(b.read()); b.write(t); } }
fn total(n: u64) -> u64 { unsafe { TOTAL += n; TOTAL } }
fn bytes() -> usize { let b = b"ab\x00c"; let s: &[u8] = b"xyz"; b.len() + s.len() + b[1] as usize }
fn ptrs(k: u8) -> i32 { fn twice(x: i32) -> i32 { x * 2 } let f: fn(i32) -> i32 = if k == 0 { twice } else { |x| x - 1 }; let l: [fn(i32) -> i32; 2] = [f, twice]; l[0](10) + l[1](1) }
fn many(s: &str) -> usize { let a = [s; 3]; let b = [(1u8, 2u64); 4]; let c = [None::<String>; 0]; let d = [[1u16; 3]; 2]; a.len() + a[2].len() + b[3].1 as usize + c.len() + d[1][2] as usize }
fn show<T: Debug + ?Sized>(x: &T) -> String { format!("<{x:?}|{:>5}|{:04x}|{:.2}|{}>", 42, 255u8, 1.0f32 / 3.0, NAME) }
fn refs() -> (&'static f64, &'static Option<i32>, &'static [u128; 2], &'static u32, &'static (f32, bool)) { (&1.25, &Some(-3), &[1, u128::MAX], &(3 * 7 + 1), &(0.5, !true)) }
fn over(a: u128, b: u32) -> u128 { a << b }
fn main() {
    println!("{} {}", floats(1.5, 0.25), floats(40.0, 7.75)); println!("{:?} {:?} {:?}", casts(-3.99), casts(300.7), casts(f64::NAN));
    println!("{:?} {:?}", wide(12345678901234567890123, -77), wide(u128::MAX, i128::MAX)); println!("{} {} {} {}", arms(-5), arms(3), arms(i128::MAX), arms(-6));
    let mut v = TABLE; println!("{} {v:?}", raw(&mut v)); let (mut a, mut b) = (String::from("x"), String::from("y")); swap(&mut a, &mut b); println!("{a}{b}");
    consts(); more();
}
fn consts() {
    println!("{} {} {} {} {}", A.n(), B(1u64).n(), A::F, <B<u8> as Size>::F, B::<u16>::N); let b = Buf([1, 2, 200]); println!("{} {} {:?}", b.sum(), b.last(), flag::<true, 'q'>());
}
fn more() {
    println!("{} {} {} {}", total(5), total(6), COUNT, WORDS[1]); println!("{} {} {} {}", bytes(), ptrs(0), ptrs(1), many("four")); println!("{} {} {}", show("s"), show(&[1.5]), show(&(1, 'c')));
    println!("{:?}", refs()); println!("{}", over(1, 127)); println!("{}", over(1, std::env::args().count() as u32 + 127));
}
