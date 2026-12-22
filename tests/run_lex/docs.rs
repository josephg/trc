//! About this file.
/*! And /* more */ */
extern "C" { fn putchar(c: i32) -> i32; }
fn b(s: &[u8]) { let mut i = 0; while i < s.len() { let h = |d: u8| unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); }; h(s[i] >> 4); h(s[i] & 15); i += 1; } unsafe { putchar(10); } }
fn p(s: &str) { b(s.as_bytes()); }
fn n(x: u32) { let l = [(x >> 24) as u8, (x >> 16) as u8, (x >> 8) as u8, x as u8]; b(&l); }

/// A macro with documentation in its rules.
macro_rules! def { ($(#[$m:meta])* struct $n:ident { $($(#[$f:meta])* $x:ident),* }) => { $(#[$m])* struct $n { $(/// a field
    $(#[$f])* $x: u32),* } } }
macro_rules! text { ($(#[doc = $t:literal])*) => { $(p($t);)* } }
macro_rules! inner { (#![doc = $t:literal]) => { p($t); } }
/// A struct.
/** Of
 two /* nested */ fields. */
struct S { /// one
    a: u32,
    /** two */ b: u32 }
//// Four are none, nor /***/ this.
struct T(/// first
    u32, /** second */ u32);
/// An enum
#[allow(dead_code)] /// with attributes
enum E { /// x
    A, /// y
    B(/// of
        u32), C { /** z */ c: u32 } }
mod m {
    //! Inner.
    #![allow(dead_code)]
    //! Again.
    /// f
    pub fn f() -> u32 { //! inner
        /// on a statement
        let x = 1; /// and one
        // with another comment
        let y = 2; x + y }
}
trait R { /// method
    fn g(&self) -> u32; }
impl R for S { /// here too
    fn g(&self) -> u32 { match self.a { /// arm
            1 => self.b, /** other */ _ => 0 } } }
def! { /// hello
    /** block */
    struct D { /// one
        x, y } }
fn args(a: u32, /* no */ b: u32) -> u32 { a + b }
fn main() {
    let q = 2 > 1; if !{ /// not in a macro
        let x = q; x } { n(77); }
    n(args(/// x
        1, /// y
        2)); let a = [/// x
        1u32, /// y
        2]; n(a[1]); let t = (1u32, /** z */ 2u32); n(t.1);
    { let d = D { x: 1, y: 2 }; n(d.x + d.y); }
    text!(/// one
        /** two
 lines */ ///
        //// not this
        #[doc = "three"]);
    inner!(//! in
    ); inner!(/*!*/);
    let s = S { a: 1, b: 5 }; n(s.g()); let t = T(1, 2); n(t.0 + t.1); n(m::f()); let e = E::B(3); if let E::B(x) = e { n(x); }
}
