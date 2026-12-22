extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! a { () => { () } } macro_rules! b { () => { out(1) } } macro_rules! n { () => { return } }
macro_rules! u { ($($s:stmt)*) => { $($s)* } }
fn f() { a!() } fn g() { b!() } fn h() { b! {} } fn i() { n!() } fn j() { n! {} } fn k() -> () { if true { b!() } else { b!{} } }
fn l() { u! { out(3); out(4) } u!(out(5);); }
fn main() { f(); g(); h(); i(); j(); k(); let x = { b!(); 4 }; out(x); if true { a!() } let c = || b!(); c(); match 1 { 1 => b!(), _ => a!(), } match 1 { _ => { b! {} b!() } } }
