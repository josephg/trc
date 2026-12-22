#![feature(decl_macro)]
// Names in the body of a `macro` are those of its module, and it may use what is private there.
fn helper() -> i32 { 1 }
struct Secret(i32);
const K: i32 = 7;
macro_rules! outer { () => { 70 } }
mod lib {
    pub fn helper() -> i32 { 100 }
    const K: i32 = 1000;
    #[derive(Clone, Copy)]
    pub struct Secret { x: i32, pub y: i32 }
    impl Secret { pub fn new(x: i32) -> Secret { Secret { x, y: 1 } } fn twice(self) -> i32 { self.x * 2 } const SEVEN: i32 = 7; }
    enum Hidden { A(i32), B }
    trait Tr { fn tr(&self) -> i32; }
    impl Tr for i32 { fn tr(&self) -> i32 { *self + 5 } }
    mod deep { pub fn f() -> i32 { 3 } pub macro inner() { super::helper() + self::f() } }
    macro_rules! mine { ($e:expr) => { $e + helper() } }
    use mine;
    macro local() { K }
    pub macro call() { helper() }
    pub macro both($e:expr) { $e + helper() + K }
    pub macro read($s:expr) { $s.x }
    pub macro make($v:expr) { Secret { x: $v, y: 2 } }
    pub macro types($v:expr) {{ let s: Secret = Secret { x: $v, y: 2 }; let Secret { x, .. } = s; x }}
    pub macro via() { mine!(1) }
    pub macro nested() { local!() + deep::inner!() }
    pub macro generic($t:ty) { <$t as Tr>::tr(&2) }
    pub macro func($name:ident) { fn $name(s: Secret) -> i32 { s.x + helper() } }
    pub macro items($name:ident, $get:ident) { mod $name { pub fn $get() -> i32 { 9 } } }
    pub macro own() {{ fn only_here() -> i32 { 13 } only_here() }}
    pub macro import() {{ use self::deep::f; f() }}
}
lib::func!(fun);
lib::items!(gen, get);
// Calls itself beside items that it makes.
macro marks { ($(#[$a:meta])* $t:ident for $({$($g:tt)*})? $x:ty $(, $($rest:tt)*)?) => { $(#[$a])* impl<$($($g)*)?> $t for $x {} marks! { $(#[$a])* $t for $($($rest)*)? } }, ($(#[$a:meta])* $t:ident for) => {} }
trait Mark { fn mark(&self) -> i32 { 6 } }
marks! { #[allow(unused)] Mark for u8, {T: Copy} *const T, i64 }
fn main() {
    assert!(1u8.mark() + (&3 as *const i32).mark() + 1i64.mark() == 18);
    let x = 5;
    assert!(helper() == 1 && Secret(3).0 == 3 && K == 7);
    assert!(lib::call!() == 100);
    assert!(lib::both!(helper() + K) == 8 + 1100);
    let s = lib::Secret::new(21);
    assert!(lib::make!(x).y == 2);
    assert!(lib::types!(x) == 5);
    assert!(lib::via!() == 101);
    assert!(lib::nested!() == 1103);
    assert!(fun(s) == 121 && gen::get() == 9);
    assert!(lib::own!() == 13 && lib::import!() == 3);
    assert!(outer!() == 70);
}
