// Associated consts of every class, of types only the instance knows, and of generic impls.

extern "C" {
    fn putchar(c: i32) -> i32;
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn line(n: u64) {
    num(n);
    unsafe {
        putchar(10);
    }
}

fn text(s: &str) {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        unsafe {
            putchar(b[i] as i32);
        }
        i += 1;
    }
    line(b.len() as u64);
}
#[derive(Clone, Copy)]
struct Big {
    a: u64,
    b: [u16; 3],
    s: &'static str,
}
trait Zero: Copy {
    const ZERO: Self;
    const PAIR: (Self, u8) = (Self::ZERO, 9);
    const LIST: [Self; 3] = [Self::ZERO; 3];
    fn code(self) -> u64;
}
impl Zero for i16 {
    const ZERO: Self = -3;
    fn code(self) -> u64 {
        (self as i64 + 100) as u64
    }
}
impl Zero for bool {
    const ZERO: bool = true;
    const LIST: [Self; 3] = [false, true, false];
    fn code(self) -> u64 {
        self as u64 + 40
    }
}
impl Zero for &'static str {
    const ZERO: Self = "zero";
    fn code(self) -> u64 {
        self.len() as u64 * 11
    }
}
impl Zero for () {
    const ZERO: () = ();
    fn code(self) -> u64 {
        7
    }
}
impl Zero for Big {
    const ZERO: Big = Big { a: 1 << 40, b: [1, 2, 65535], s: "big" };
    fn code(self) -> u64 {
        self.a + self.b[2] as u64 + self.s.len() as u64
    }
}
impl Zero for &'static u64 {
    const ZERO: &'static u64 = &77;
    fn code(self) -> u64 {
        *self
    }
}
#[derive(Clone, Copy)]
enum Opt<T> {
    None,
    Some(T),
}
impl<T: Zero> Zero for Opt<T> {
    const ZERO: Self = Opt::Some(T::ZERO);
    fn code(self) -> u64 {
        match self {
            Opt::None => 0,
            Opt::Some(t) => t.code() + 1000,
        }
    }
}
fn all<T: Zero>() -> u64 {
    let z = T::ZERO;
    let mut p = T::PAIR;
    let mut l = T::LIST;
    l[1] = z;
    p.1 += 1;
    let r = &T::LIST;
    let mut i = 0;
    let mut n = 0;
    while i < 3 {
        n = n * 3 + l[i].code() + r[i].code();
        i += 1;
    }
    n + p.0.code() * p.1 as u64 + T::PAIR.1 as u64
}

trait Named {
    const NAME: &'static str = "unnamed";
    const N: usize = Self::NAME.len() + 1;
    const T: &'static [u8] = &[1, 2, 3];
}
impl Named for u8 {
    const NAME: &'static str = "byte";
}
impl Named for u16 {}
impl<A: Named, B: Named> Named for (A, B) {
    const N: usize = A::N * 10 + B::N;
    const T: &'static [u8] = B::T;
}
fn show<T: Named>() {
    text(T::NAME);
    line(T::N as u64 + T::T[2] as u64);
}
// An inherent const of a generic type.
struct W<T>(T);
impl<T> W<T> {
    const SIZE: usize = core::mem::size_of::<T>() + 1;
    const TWICE: usize = Self::SIZE * 2;
    fn size(&self) -> usize {
        Self::TWICE + W::<(T, T)>::SIZE
    }
}
trait Conv<T> {
    const K: u8;
}
impl Conv<u8> for u8 {
    const K: u8 = 1;
}
impl Conv<u16> for u8 {
    const K: u8 = 2;
}
fn k<A: Conv<B>, B>() -> u8 {
    <A as Conv<B>>::K
}
static S: [u8; <(u8, u16) as Named>::N] = [1; <(u8, u16) as Named>::N];
fn classify<T: Named>(n: u64) -> u64 {
    match n {
        <u8 as T0s>::T0 => 1,
        _ => T::N as u64,
    }
}
trait T0s {
    const T0: u64 = 4;
}
impl T0s for u8 {}

fn main() {
    line(all::<i16>());
    line(all::<bool>());
    line(all::<&str>());
    line(all::<()>());
    line(all::<Big>());
    line(all::<&u64>());
    line(all::<Opt<Big>>());
    line(all::<Opt<Opt<i16>>>());
    show::<u8>();
    show::<u16>();
    show::<(u8, (u16, u8))>();
    line(W(1u32).size() as u64 + W::<u8>::SIZE as u64);
    line(k::<u8, u8>() as u64 + 10 * k::<u8, u16>() as u64);
    line(<u8 as Conv<u16>>::K as u64);
    line(S.len() as u64);
    line(classify::<u16>(4) + classify::<u16>(5));
    let mut b = Big::ZERO;
    b.b[0] = 5;
    b.a = 2;
    line(b.b[0] as u64 + Big::ZERO.b[0] as u64 + b.a);
}
