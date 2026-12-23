// Names that many traits have, and many impls of one trait for one kind of type: which method and which impl is meant must not depend on how many there are, nor on the limits in crowd.rs (tools/check.sh sets them).
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn line(n: u64) { num(n); unsafe { putchar(10); } }
macro_rules! many { ($($m:ident $t:ident $s:ident $n:literal)*) => { $(
    pub mod $m {
        pub struct $s(pub u64);
        pub trait $t { const ID: u64 = 7; fn get(&self) -> u64 { 5 } fn take(self) -> u64 where Self: Sized { 6 } fn make(n: u64) -> u64 { n + 1 } }
        impl $t for $s { const ID: u64 = $n; fn get(&self) -> u64 { self.0 * 100 + $n } fn make(n: u64) -> u64 { n * 1000 + $n } }
        impl $t for u64 { fn get(&self) -> u64 { *self + $n } fn take(self) -> u64 { self * 10 + $n } }
        impl From<$s> for u64 { fn from(x: $s) -> u64 { x.0 + $n } }
        impl From<$s> for super::Any { fn from(x: $s) -> super::Any { super::Any(x.0 * 2 + $n) } }
        impl super::Of<$s> for u8 { fn of(&self) -> u64 { *self as u64 + $n } }
        impl super::Of<[$s; 2]> for u8 { fn of(&self) -> u64 { *self as u64 + 100 + $n } }
        impl<T> super::Of<(T, $s)> for u8 { fn of(&self) -> u64 { *self as u64 + 200 + $n } }
        impl super::Tag for super::W<$s> { const N: u64 = $n; }
        pub trait Blanket { fn blanket(&self) -> u64 { 1000 + $n } }
        impl<T: Copy> Blanket for T {}
        impl Blanket for $s { fn blanket(&self) -> u64 { 2000 + $n } }
        impl<'a> super::Tag for &'a $s { const N: u64 = 100 + $n; }
        impl super::Tag for ($s, u8) { const N: u64 = 200 + $n; }
    }
)* } }
many! { m0 T0 S0 0 m1 T1 S1 1 m2 T2 S2 2 m3 T3 S3 3 m4 T4 S4 4 m5 T5 S5 5 m6 T6 S6 6 m7 T7 S7 7 m8 T8 S8 8 m9 T9 S9 9 m10 T10 S10 10 m11 T11 S11 11 m12 T12 S12 12 m13 T13 S13 13 m14 T14 S14 14 m15 T15 S15 15 m16 T16 S16 16 m17 T17 S17 17 m18 T18 S18 18 m19 T19 S19 19 m20 T20 S20 20 m21 T21 S21 21 m22 T22 S22 22 m23 T23 S23 23 }
pub struct Any(u64);
pub struct W<T>(T);
pub trait Of<T> { fn of(&self) -> u64; }
pub trait Tag { const N: u64; fn tag(&self) -> u64 { Self::N } }
// One more for each kind, that fits all types without an impl of their own there.
impl<T> Of<Vec1<T>> for u8 { fn of(&self) -> u64 { 999 } }
pub struct Vec1<T>(T);
impl<T: Copy> Tag for [T; 3] { const N: u64 = 77; }
fn tag<T: Tag>(t: T) -> u64 { t.tag() }

// Only the trait in scope counts, though `u64` has all of them.
fn scope() {
    { use m3::T3; line(1u64.get()); line(1u64.take()); line(<u64 as T3>::make(1)); line(u64::make(2)); }
    { use m20::T20; line(1u64.get()); line(m20::S20(2).get()); line(m20::S20::make(4)); line(m20::S20::ID); line(<u64 as T20>::ID); }
    { use m4::T4 as _; line((&&5u64).get()); }
    { use m0::*; line(S0(3).get()); line((&mut S0(4)).get()); line(S0(4).take()); }
}
// With all in scope the type decides.
fn types() { use m1::*; use m2::*; use m3::*; line(S1(1).get()); line(S2(1).get()); line(S3(1).get()); line(S2::make(1)); }

// Bounds bring methods without the trait in scope; those of supertraits too.
mod sup { pub trait Up { fn get(&self) -> u64; } pub trait Down: Up { fn low(&self) -> u64 { self.get() + 1 } } impl Up for i8 { fn get(&self) -> u64 { 8 } } impl Down for i8 {} pub struct G<T>(pub T); impl<T: Up> Up for G<T> { fn get(&self) -> u64 { self.0.get() * 2 } } }
fn bound<T: m5::T5>(t: T) -> u64 { t.get() }
fn bound2<T: m5::T5 + sup::Down>(t: &T, u: impl m6::T6) -> u64 { t.low() * 1000 + u.get() + T::make(3) }
fn sup_bound<T: sup::Down>(t: &T) -> u64 { t.get() + t.low() }
fn inner<T: sup::Up>(t: T) -> u64 { use sup::Up; sup::G(t).get() }
impl sup::Up for m5::S5 { fn get(&self) -> u64 { 11 } } impl sup::Down for m5::S5 {}
fn dynamic(a: &dyn dy::T7D, b: &dyn sup::Down) -> u64 { a.get() * 100 + b.get() + b.low() }
mod dy { pub trait X { fn get(&self) -> u64; } pub trait T7D: X {} }
impl dy::T7D for u8 {} impl dy::X for u8 { fn get(&self) -> u64 { *self as u64 } }

// A blanket impl, and one with a bound that does not hold for some.
mod blanket { pub trait Ext { fn get(&self) -> u64 { 42 } fn put(&mut self) -> u64 { 43 } } impl<T: Copy> Ext for T {} pub struct NoCopy; pub trait Ref { fn get(self) -> u64; } impl<'a> Ref for &'a NoCopy { fn get(self) -> u64 { 44 } } }
fn blankets() { { use m21::Blanket; line(1u8.blanket()); line(m21::S21(1).blanket()); line(m21::Blanket::blanket(&'c')); } { use blanket::Ext; line(1u8.get()); line('c'.put()); line((&blanket::NoCopy).get()); line([1u8; 2].get()); } { use blanket::Ref; line(blanket::NoCopy.get()); } }

// An inherent method comes first, unless one of a trait takes less.
struct Own(u64);
impl Own { fn get(&self) -> u64 { 1 } fn take(&self) -> u64 { 2 } fn make(n: u64) -> u64 { n } }
impl m8::T8 for Own {}
fn inherent() { use m8::T8; line(Own(1).get()); line(Own(1).take()); line(Own::make(9)); line(<Own as T8>::make(9)); line(T8::get(&Own(0))); }

fn impls() {
    line(m9::S9(1).into()); line(u64::from(m10::S10(1))); let a: Any = m11::S11(4).into(); line(a.0); line(Any::from(m12::S12(1)).0); line(u64::from(7u8));
    line(Of::<m13::S13>::of(&1)); line(Of::<[m14::S14; 2]>::of(&1)); line(Of::<(char, m15::S15)>::of(&1)); line(<u8 as Of<Vec1<m15::S15>>>::of(&1));
    line(tag(W(m16::S16(0)))); line(tag(&m17::S17(0))); line(tag((m18::S18(0), 1))); line(tag([1, 2, 3])); line(<W<m19::S19> as Tag>::N);
}
fn main() {
    scope(); types(); line(bound(m5::S5(2))); line(bound(9)); line(bound2(&m5::S5(1), m6::S6(1))); line(sup_bound(&1i8)); line(inner(1i8)); line(inner(sup::G(1i8)));
    line(dynamic(&3u8, &1i8)); blankets(); inherent(); impls();
}
