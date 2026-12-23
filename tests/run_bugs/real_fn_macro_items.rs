mod m { macro_rules! mk { ($n:ident $v:expr) => { fn $n() -> u8 { $v } struct S; impl S { fn g(&self) -> u8 { $v + 1 } } } } pub(crate) use mk; macro_rules! deep { ($n:ident) => { crate::m::mk! { $n 7 } } } pub(crate) use deep; }
mod w { pub(crate) use crate::m::*; }
fn a() -> u8 { crate::m::mk! { f 1 } f() + S.g() }
fn b() -> u8 { use m::mk; mk! { f 2 } f() + S.g() }
fn c() -> u8 { use w::*; mk!(f 3); f() + S.g() }
fn d() -> u8 { use w::deep as q; q! { f } f() + S.g() }
fn e() -> u8 { let x = { use w::deep; deep!(f); f() }; let y = || { crate::w::mk!(f 9); f() }; x + y() }
fn f() -> u8 { macro_rules! inner { () => { fn h() -> u8 { 5 } } } inner!(); h() }
fn g() -> u8 { macro_rules! def { ($m:ident) => { macro_rules! $m { () => { const K: u8 = 6; } } } } def!(z); z!(); K }
struct T; impl T { fn t(&self) -> u8 { crate::w::mk!(f 4); f() } } const C: u8 = { crate::w::mk!(f2 4); 3 };
fn main() { println!("{} {} {} {} {} {} {} {} {}", a(), b(), c(), d(), e(), f(), g(), T.t(), C); }
