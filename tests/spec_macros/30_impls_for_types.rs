// Item position: impls of traits for many types, generic impls, and impls for all pairs of types.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}

trait Num: Copy {
    const BITS: i64;
    const MIN: Self;
    fn to(self) -> i64;
    fn of(x: i64) -> Self;
    fn plus(self, o: Self) -> Self;
    fn less(self, o: Self) -> bool;
}
macro_rules! num {
    ($($t:ident: $b:literal),* $(,)?) => {
        $(
            impl Num for $t {
                const BITS: i64 = $b;
                const MIN: $t = $t::MIN;
                fn to(self) -> i64 {
                    self as i64
                }
                fn of(x: i64) -> $t {
                    x as $t
                }
                fn plus(self, o: $t) -> $t {
                    self.wrapping_add(o)
                }
                fn less(self, o: $t) -> bool {
                    self < o
                }
            }
        )*
    };
}
num! { i8: 8, i16: 16, i32: 32, i64: 64, isize: 64, u8: 8, u16: 16, u32: 32, u64: 64, usize: 64 }
trait Conv<T> {
    fn conv(self) -> T;
}
macro_rules! conv {
    ($($a:ident => $($b:ident)*;)*) => {
        $($(
            impl Conv<$b> for $a {
                fn conv(self) -> $b {
                    self as $b
                }
            }
        )*)*
    };
}
conv! {
    u8 => u16 u32 i64;
    i64 => u8 u16;
}
trait Visit {
    fn visit(&self) -> i64;
}
macro_rules! tuples {
    ($(($($T:ident . $i:tt),+))*) => {
        $(
            impl<$($T: Visit),+> Visit for ($($T,)+) {
                fn visit(&self) -> i64 {
                    let mut t = 0;
                    $(t = t * 10 + self.$i.visit();)+
                    t
                }
            }
        )*
    };
}
tuples! {
    (A.0)
    (A.0, B.1)
    (A.0, B.1, C.2)
}
macro_rules! visit {
    ($({$($g:ident),*})? $t:ty where |$s:ident| $e:expr) => {
        impl $(<$($g: Visit),*>)? Visit for $t {
            fn visit(&$s) -> i64 {
                $e
            }
        }
    };
}
struct Two<T, U> {
    t: T,
    u: U,
}
visit!(i64 where |self| *self);
visit!(bool where |self| if *self { 1 } else { 0 });
visit!({T, U} Two<T, U> where |self| self.t.visit() + self.u.visit());
visit!({T} &T where |self| (**self).visit());
visit!({T} [T; 2] where |self| self[0].visit() * self[1].visit());
fn sum<T: Num>(a: &[T]) -> T {
    let mut t = T::of(0);
    for i in 0..a.len() {
        t = t.plus(a[i]);
    }
    t
}
fn show<T: Num>(x: T) {
    p(x.to());
    p(T::BITS + T::MIN.less(T::of(0)) as i64);
}
macro_rules! all {
    ($($t:ty)*) => {
        $(
            let a: [$t; 3] = [100, 27, 50];
            show(sum(&a));
        )*
    };
}
fn main() {
    all!(i8 u8 i16);
    all!(u32 isize usize);
    nl();
    let x: u8 = 300i64.conv();
    let y: i64 = x.conv();
    p(y + Conv::<u16>::conv(70000i64) as i64);
    nl();
    p((1i64,).visit());
    p((1i64, true, 3i64).visit());
    p((Two { t: 4i64, u: true }, (&2i64, [3i64, 3])).visit());
    nl();
}
