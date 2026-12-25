// Fragments of macros that rustc takes there.
#![allow(warnings)]
#[derive(Clone, Copy)]
struct A;
trait T {}
const N: usize = 1;
static N2: u8 = 1;
mod a { pub fn b() {} }
fn t0() {
    macro_rules! m { ($x:path) => {
        type X = $x;
    } }
    m!(A);
}
fn t1() {
    macro_rules! m { ($x:path) => {
        let x = $x;
    } }
    m!(A);
}
fn t2() {
    macro_rules! m { ($x:path) => {
        use $x as q;
    } }
    m!(a::b);
}
fn t3() {
    macro_rules! m { ($x:path) => {
        use $x::{b};
    } }
    m!(a);
}
fn t4() {
    macro_rules! m { ($x:path) => {
        let $x = A;
    } }
    m!(A);
}
fn t5() {
    macro_rules! m { ($x:path) => {
        match None::<u8> { $x => {} _ => {} }
    } }
    m!(None);
}
fn t6() {
    macro_rules! m { ($x:path) => {
        match Some(1u8) { $x(_y) => {} _ => {} }
    } }
    m!(Some);
}
fn t7() {
    macro_rules! m { ($x:expr) => {
        type X = [u8; $x];
    } }
    m!(N);
}
fn t8() {
    macro_rules! m { ($x:literal) => {
        type X = [u8; $x];
    } }
    m!(1);
}
fn t9() {
    macro_rules! m { ($x:ty) => {
        impl T for $x {}
    } }
    m!(u8);
}
fn t10() {
    macro_rules! m { ($x:ty) => {
        fn f() -> $x { 1 } f();
    } }
    m!(u8);
}
fn t11() {
    macro_rules! m { ($x:ty) => {
        let x: $x = 1;
    } }
    m!(u8);
}
fn t12() {
    macro_rules! m { ($x:ty) => {
        let x = <$x>::max_value();
    } }
    m!(u8);
}
fn t13() {
    macro_rules! m { ($x:ty) => {
        fn f(x: *const $x) {}
    } }
    m!(u8);
}
fn t14() {
    macro_rules! m { ($x:ty) => {
        fn f(x: *const $x, y: &dyn Fn($x) -> $x) {}
    } }
    m!(u8);
}
fn t15() {
    macro_rules! m { ($x:expr) => {
        let x = &raw const $x;
    } }
    m!(N2);
}
fn t16() {
    macro_rules! m { ($x:block) => {
        const X: u8 = const $x;
    } }
    m!({ 1 });
}
fn t17() {
    macro_rules! m { ($x:block) => {
        let x = $x;
    } }
    m!({ 1 });
}
fn t18() {
    macro_rules! m { ($x:pat) => {
        let $x = 1;
    } }
    m!(_a);
}
fn t19() {
    macro_rules! m { ($x:pat) => {
        for $x in 0..2 {}
    } }
    m!(_a);
}
fn t20() {
    macro_rules! m { ($x:pat) => {
        fn f($x: u8) {} f(1);
    } }
    m!(_);
}
fn t21() {
    macro_rules! m { ($x:vis) => {
        $x struct S { $x a: u8 }
    } }
    m!(pub);
}
fn t22() {
    macro_rules! m { ($x:expr) => {
        struct S { a: u8 } let x = S { a: $x };
    } }
    m!(1);
}
fn t23() {
    macro_rules! m { ($x:expr) => {
        let c = |a: u8| -> u8 { a + $x }; c(1);
    } }
    m!(1);
}
fn t24() {
    macro_rules! m { ($x:lifetime) => {
        fn f<$x>(a: &$x u8) {}
    } }
    m!('a);
}
fn t25() {
    macro_rules! m { ($x:expr) => {
        match 1 { 1 if $x => {} _ => {} }
    } }
    m!(true);
}
fn t26() {
    macro_rules! m { ($x:ident) => {
        struct $x; enum E { $x }
    } }
    m!(Q);
}
fn t27() {
    macro_rules! m { ($x:ident) => {
        let $x = 1; let y = $x;
    } }
    m!(q);
}
fn t28() {
    macro_rules! m { ($x:ty) => {
        struct S<X = $x>(X);
    } }
    m!(u8);
}
fn t29() {
    macro_rules! m { ($x:ty) => {
        trait U { type X; } impl U for A { type X = $x; }
    } }
    m!(u8);
}
fn main() {
    t0();
    t1();
    t2();
    t3();
    t4();
    t5();
    t6();
    t7();
    t8();
    t9();
    t10();
    t11();
    t12();
    t13();
    t14();
    t15();
    t16();
    t17();
    t18();
    t19();
    t20();
    t21();
    t22();
    t23();
    t24();
    t25();
    t26();
    t27();
    t28();
    t29();
    println!("ok");
}
