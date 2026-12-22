// What a macro makes is a constant too, if it is one: a reference to it lives on.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num__(n: i128) { if n < 0 { unsafe { putchar(45); } return num__(-n); } if n >= 10 { num__(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
macro_rules! println { ($s:literal) => { unsafe { putchar(46); } }; ($s:literal, $($e:expr),+) => {{ $( { let v__ = $e; num__(v__ as i128); unsafe { putchar(32); } } )+ unsafe { putchar(10); } }}; }
mod t0 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { &ar!(3, 4)[1].0 }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t1 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { &five!() }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t2 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { &(five!() + 1) }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t3 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { &ad!(five!()) }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t4 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { rf!(4 + 5) }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t5 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { let [_, N(ref x)] = ar!(1, 2); x }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t6 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { let x = &ar!(1, five!()); &x[1].0 }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t7 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { &ar!(1, 9).last().unwrap().0 }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t8 { use super::*;
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32);
macro_rules! ar { ($($e:expr),*) => { [$(N($e)),*] } } macro_rules! five { () => { 5 } } macro_rules! ad { ($e:expr) => { $e + 1 } } macro_rules! rf { ($e:expr) => { &$e } } macro_rules! blk { ($e:expr) => { { $e } } } fn f() -> &'static i32 { &blk!(4) }
pub fn main() { let r = f(); let s = clob(); println!("", *r, s); }
}
mod t9 { use super::*;
macro_rules! ar { ($($e:expr),*) => { [$($e),*] } } macro_rules! sq { ($e:expr) => { { let t = $e; t * t } } } macro_rules! nest { ($e:expr) => { ar!($e, sq!($e), 3) } } macro_rules! st { ($f:ident $e:expr) => { S { $f: $e } } } struct S { a: i32 }
pub fn main() { for i in 0..3 { let x = i + 1; let r = &ar!(x, 2, x + 1); println!("", r[0], r[2]); let q = &nest!(x); println!("", q[1], nest!(4).iter().count() as i32); for y in ar!(i, 5).iter() { println!("", *y); } let ref z = ar!(1, x); println!("", z[1]); println!("", (&st!(a 5)).a, (&sq!(i)) + 1, *&{ i }, *&{ 7 }, ar!(7, 8)[i as usize % 2]); if i == 1 { let m = &mut ar!(1, 2); m[0] += 5; println!("", m[0]); } match ar!(1, i) { [ref a, ref b] => println!("", *a + *b) } } }
}
fn main() { t0::main(); t1::main(); t2::main(); t3::main(); t4::main(); t5::main(); t6::main(); t7::main(); t8::main(); t9::main(); }
