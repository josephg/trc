// Macros and generics: turbofish, `>>` made of two arguments, generic items from macros, bounds as `tt`.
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

trait Shape {
    fn area(&self) -> i64;
}
trait Named {
    const ID: i64;
}
struct Wrap<T> {
    t: T,
}
struct Duo<A, B>(A, B);
macro_rules! wrap {
    ($t:ty) => { Wrap<$t> };
}
macro_rules! nested {
    ($o:ident, $i:ident, $t:ty) => { $o<$i<$t>> };
}
macro_rules! generic_fn {
    ($(fn $f:ident<$($g:ident: [$($b:tt)*]),*>($($a:ident: $t:ty),*) -> $r:ty = $e:expr;)*) => {
        $(
            fn $f<$($g: $($b)*),*>($($a: $t),*) -> $r {
                $e
            }
        )*
    };
}
macro_rules! impl_shape {
    ($(<$($g:ident),+> $n:ident where |$s:ident| $e:expr;)+) => {
        $(
            impl<$($g: Shape + Named),+> Shape for $n<$($g),+> {
                fn area(&$s) -> i64 { $e }
            }
            impl<$($g: Named),+> Named for $n<$($g),+> {
                const ID: i64 = 1 $(+ 10 * <$g as Named>::ID)+;
            }
        )+
    };
}
macro_rules! size {
    ($($t:tt)+) => { core::mem::size_of::<$($t)+>() as i64 };
}
macro_rules! shapes {
    ($($t:ty = $id:expr),*) => {
        $(
            impl Shape for $t { fn area(&self) -> i64 { *self as i64 * $id } }
            impl Named for $t { const ID: i64 = $id; }
        )*
    };
}
macro_rules! show {
    ($($f:ident $(::<$($t:ty),+>)? ($($a:expr),*)),+) => {
        $(p($f$(::<$($t),+>)?($($a),*));)+
    };
}
shapes!(u8 = 2, i64 = 3);
impl_shape! {
    <T> Wrap where |self| self.t.area() + 1;
    <A, B> Duo where |self| self.0.area() * self.1.area();
}
generic_fn! {
    fn total<A: [Shape], B: [Shape + Named]>(a: &A, b: &B) -> i64 = a.area() + b.area() + B::ID;
    fn make<T: [Copy]>(t: T, n: i64) -> Duo<T, wrap!(i64)> = Duo(t, Wrap { t: n });
    fn id_of<T: [Named]>(_t: &T) -> i64 = T::ID;
    fn tag<T: [Named]>() -> i64 = <T>::ID;
}
fn main() {
    let w: wrap!(i64) = Wrap { t: 4 };
    p(w.area());
    let n: nested!(Wrap, Wrap, u8) = Wrap { t: Wrap { t: 5 } };
    p(n.area());
    p(total(&w, &n));
    let d = make(6u8, 7);
    p(d.area());
    p(id_of(&d));
    p(total(&d, &Duo(1u8, 2u8)));
    nl();
    show!(tag::<u8>(), tag::<wrap!(i64)>(), tag::<Duo<Wrap<u8>, Wrap<Wrap<i64>>>>(), id_of(&5u8));
    show!(total::<u8, i64>(&1, &2));
    nl();
    p(size!(Wrap<Wrap<u16>>));
    p(size!([Duo<u8, Wrap<u8>>; 3]));
    p(size!(wrap!(Duo<i64, i64>)));
    nl();
}
