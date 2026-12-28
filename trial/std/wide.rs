// Integers of 128 bits: each operator on values that only the run knows, with panics and their messages, in generic fns, enums and patterns.
use std::fmt::Debug;
use std::ops::*;
use std::panic::{catch_unwind, set_hook, UnwindSafe};
#[inline(never)] fn hide<T>(x: T) -> T { std::hint::black_box(x) }
fn told<T: Debug>(what: &str, f: impl FnOnce() -> T + UnwindSafe) {
    match catch_unwind(f) {
        Ok(x) => println!("{what}: {x:?}"),
        Err(e) => println!("{what}: panic {:?}", e.downcast_ref::<&str>().map(|s| s.to_string()).or(e.downcast_ref::<String>().cloned())),
    }
}
fn add(a: u128, b: u128) -> u128 { a + b }
fn sub(a: u128, b: u128) -> u128 { a - b }
fn mul(a: u128, b: u128) -> u128 { a * b }
fn div(a: u128, b: u128) -> u128 { a / b }
fn rem(a: u128, b: u128) -> u128 { a % b }
fn iadd(a: i128, b: i128) -> i128 { a + b }
fn isub(a: i128, b: i128) -> i128 { a - b }
fn imul(a: i128, b: i128) -> i128 { a * b }
fn idiv(a: i128, b: i128) -> i128 { a / b }
fn irem(a: i128, b: i128) -> i128 { a % b }
fn neg(a: i128) -> i128 { -a }
fn bits(a: u128, b: u128) -> [u128; 4] { [a & b, a | b, a ^ b, !a] }
fn ibits(a: i128, b: i128) -> [i128; 4] { [a & b, a | b, a ^ b, !a] }
fn compared(a: u128, b: u128) -> [bool; 6] { [a == b, a != b, a < b, a <= b, a > b, a >= b] }
fn icompared(a: i128, b: i128) -> [bool; 6] { [a == b, a != b, a < b, a <= b, a > b, a >= b] }
fn shl(a: u128, n: u32) -> u128 { a << n }
fn shr(a: u128, n: i8) -> u128 { a >> n }
fn ishr(a: i128, n: u64) -> i128 { a >> n }
fn ishl(a: i128, n: u128) -> i128 { a << n }
fn narrow(a: u32, n: u128) -> (u32, u32) { (a << n, a >> n) }
fn fixed(a: u128) -> [u128; 8] { [a << 0, a << 1, a << 63, a << 64, a << 100, a >> 7, a >> 64, a >> 127] }
fn ifixed(a: i128) -> [i128; 7] { [a >> 0, a >> 1, a >> 63, a >> 64, a >> 65, a >> 127, a << 70] }
fn by_known(a: u128) -> [u128; 8] { [a / 8, a % 8, a / (1 << 90), a % (1 << 90), a / 10, a % 10, a * 3, a / 1] }
fn small(a: u64, b: u64) -> [u128; 5] { let (a, b) = (a as u128, b as u128); [a * b, a + b, a / 7, a % 7, (a << 64) | b] }
fn assign(mut a: u128, b: u128) -> u128 { a += b; a ^= b << 3; a -= 1; a |= 1; a &= !b; a <<= 2; a >>= 1; a *= 1; a %= 1 << 120; a /= 3; a }
fn from_ints(a: u8, b: i8, c: u32, d: i32, e: i64, f: bool, g: char, h: usize) -> ([u128; 8], [i128; 8]) {
    ([a as u128, b as u128, c as u128, d as u128, e as u128, f as u128, g as u128, h as u128], [a as i128, b as i128, c as i128, d as i128, e as i128, f as i128, g as i128, h as i128])
}
fn to_ints(a: u128, b: i128) -> (u8, i8, u16, i32, u64, i64, usize, i128, u128) { (a as u8, b as i8, a as u16, b as i32, a as u64, b as i64, a as usize, a as i128, b as u128) }
fn floats(a: u128, b: i128, c: f32, d: f64) -> (f32, f64, f32, f64, u128, i128, u128, i128) { (a as f32, a as f64, b as f32, b as f64, c as u128, c as i128, d as u128, d as i128) }
fn rests(a: f32, b: f32, c: f64, d: f64) -> (f32, f64) { let mut x = a % b; x %= 0.75; (x, c % d) }
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)] enum Holds { None, Small(u8), Wide(u128), Signed { a: i128, b: u8 } }
#[repr(u128)] #[derive(Debug, Clone, Copy, PartialEq)] enum Far { A = 1, B = u128::MAX, C = 1 << 64 }
#[repr(i16)] #[derive(Clone, Copy)] enum Near { A = -3, B = 700 }
enum One { Only = 9 }
fn held(x: Holds) -> u128 { match x { Holds::None => 0, Holds::Small(n) => n as u128, Holds::Wide(n) if n > 5 => n - 5, Holds::Wide(n) => n, Holds::Signed { a, b } => a as u128 + b as u128 } }
fn far(n: u8) -> Far { match n { 0 => Far::A, 1 => Far::B, _ => Far::C } }
fn which(x: Far) -> u8 { match x { Far::A => 1, Far::B => 2, Far::C => 3 } }
fn casts(x: Near) -> (i128, u128, u8, i128) { (x as i128, x as u128, x as u8, One::Only as i128) }
fn arms(x: u128) -> u8 { match x { 0 => 0, 1 | 2 => 1, 18446744073709551616 => 2, 100..=18446744073709551617 => 3, u128::MAX => 4, _ => 5 } }
fn iarms(x: i128) -> u8 { match x { i128::MIN..=-1000 => 0, -7 => 1, -999..0 => 2, 0 => 3, 1.. => 4 } }
fn option(x: Option<u128>) -> Option<i128> { let n = x?; Some(n as i128 - 1) }
struct Fixed<const N: u128, const M: i128>;
impl<const N: u128, const M: i128> Fixed<N, M> { const TWICE: u128 = N * 2; fn all(&self) -> (u128, i128, u128, bool) { (N, M - 1, Self::TWICE, N > 7) } }
trait Math: Copy + Add<Output = Self> + Mul<Output = Self> + PartialOrd { const TOP: Self; fn grow(self, by: Self) -> Self { if self > by { self * by + self } else if self == by { self } else { Self::TOP } } }
impl Math for u128 { const TOP: u128 = u128::MAX; } impl Math for i128 { const TOP: i128 = i128::MIN; } impl Math for u8 { const TOP: u8 = 1; }
fn sum<T: Math>(l: &[T]) -> T { let mut s = l[0]; for x in l { s = s.grow(*x); } s }
fn pass(a: u8, b: u128, c: (i128, u8), d: &u128, e: &mut i128) -> (u128, i128) { *e += c.0; (b + *d + a as u128, *e - c.1 as i128) }
fn through(f: fn(u128, u128) -> u128, g: impl Fn(u128) -> i128, x: u128) -> i128 { g(f(x, x)) }
fn digits(mut n: u128) -> String { let mut s = vec![]; loop { s.push(b'0' + (n % 10) as u8); n /= 10; if n == 0 { break; } } s.reverse(); String::from_utf8(s).unwrap() }
fn count(from: u128, to: u128) -> u64 { let mut n = 0; for i in from..to { n += (i & 3) as u64; } n }
static WIDE: u128 = 0x0123456789abcdef_0011223344556677; const BASE: u128 = 1 << 77;
fn consts(a: u128) -> (u128, u128, u128, &'static i128) { (a % BASE, a / BASE, WIDE - a % 5, &-170141183460469231731687303715884105728) }
struct Noisy(u128); impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0); } }
fn drops(a: u128, b: u128) -> u128 { let x = Noisy(a); let y = Noisy(b * 2); let z = Noisy(x.0 * y.0); z.0 + x.0 }
fn values() -> [u128; 12] { [0, 1, 2, 7, u64::MAX as u128, 1 << 64, (1 << 64) + 1, 0x0123456789abcdef_fedcba9876543210, 1 << 127, i128::MAX as u128, u128::MAX - 1, u128::MAX] }
fn main() {
    // Places are not looked at: the seam gives none yet.
    set_hook(Box::new(|_| {}));
    for a in values() {
        let ia = a as i128;
        println!("{a} {ia} {:?} {:?} {:?} {} {} {}", fixed(hide(a)), ifixed(ia), to_ints(a, ia), arms(a), iarms(ia), digits(a)); told("by_known", move || by_known(a)); told("neg", move || neg(ia));
        println!("{:?} {:?} {:?}", floats(a, ia, 1.5e9, -7.25e30), option(Some(a / 4 + 1)), held(Holds::Wide(a)));
        for b in values() {
            let ib = b as i128;
            told("add", move || add(a, b)); told("sub", move || sub(a, b)); told("mul", move || mul(a, b)); told("div", move || div(a, b)); told("rem", move || rem(a, b));
            told("iadd", move || iadd(ia, ib)); told("isub", move || isub(ia, ib)); told("imul", move || imul(ia, ib)); told("idiv", move || idiv(ia, ib)); told("irem", move || irem(ia, ib));
            println!("{:?} {:?} {:?} {:?}", bits(a, b), ibits(ia, ib), compared(a, b), icompared(ia, ib));
        }
        for n in [0u8, 1, 31, 32, 63, 64, 65, 127, 128, 200, 255] {
            told("shl", move || shl(a, n as u32)); told("shr", move || shr(a, n as i8)); told("ishr", move || ishr(ia, n as u64)); told("ishl", move || ishl(ia, n as u128)); told("ishl far", move || ishl(ia, (n as u128) << 64)); told("narrow", move || narrow(a as u32, n as u128));
        }
        told("assign", move || assign(a, 12345)); told("drops", move || drops(a, 3)); told("consts", move || consts(a));
    }
    more();
}
fn more() {
    println!("{:?} {:?}", small(u64::MAX, u64::MAX), small(3, 5)); println!("{:?}", from_ints(200, -100, 4_000_000_000, -5, i64::MIN, true, 'z', usize::MAX));
    println!("{:?} {:?}", rests(7.5, 2.0, -1e300, 0.3), rests(-7.5, 0.0, 5.5, f64::INFINITY));
    for x in [Holds::None, Holds::Small(3), Holds::Wide(5), Holds::Signed { a: -1, b: 1 }] { told("held", move || held(x)); println!("{:?}", x.partial_cmp(&Holds::Wide(4))); }
    for n in 0..3 { println!("{:?} {}", far(n), which(far(n))); } println!("{:?} {:?}", casts(Near::A), casts(Near::B));
    println!("{:?} {:?}", Fixed::<{ 1 << 100 }, -4>.all(), Fixed::<5, { i128::MAX }>.all()); println!("{} {} {}", sum(&[9u128, 4, 3]), sum(&[-9i128, 4, 3]), sum(&[2u8, 1, 1]));
    let mut e = 5; println!("{:?} {e}", pass(1, 2, (3, 4), &5, &mut e)); println!("{} {:?}", through(mul, |x| -(x as i128), 1 << 50), option(None)); println!("{}", count((1 << 64) - 3, (1 << 64) + 6));
    println!("{:?}", (0..5u128).map(|x| x * x << 70).rev().collect::<Vec<_>>()); println!("{:?} {:?}", "340282366920938463463374607431768211455".parse::<u128>(), i128::from_str_radix("-zz", 36));
}
