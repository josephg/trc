extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! two { () => { out(1); out(2); } }
macro_rules! val { ($e:expr) => { $e } }
macro_rules! semi { ($e:expr) => { $e; } }
macro_rules! empty { ($($t:tt)*) => {} }
macro_rules! lets { ($($n:ident)*) => { $(let $n = 3;)* } }
macro_rules! block { ($b:block) => { $b } }
fn f() -> i32 { two!(); val!(5) }
fn g() -> i32 { val! { 6 } }
fn h(x: i32) -> i32 { if x > 1 { val!(7) } else { two! {} 8 } }
fn i() { two! {} two!(); empty!(); empty! { a b } semi!(out(3)); two!{}; }
fn j() -> i32 { let x = val!{ 5 } + 1; val!{ x }.wrap() }
trait W { fn wrap(self) -> i32; } impl W for i32 { fn wrap(self) -> i32 { self + 1 } }
fn k() -> i32 { return val!(4); }
fn l(x: i32) -> i32 { match x { 1 => val!(1), 2 => { val! { 2 } } _ => val! { 3 }, } }
fn main() { out(f()); out(g()); out(h(1)); out(h(2)); i(); out(j()); out(k()); out(l(1) + l(2) + l(3)); lets!(a b); out(a + b); block!({ out(4); }); let q = block!({ 5 }); out(q); empty!{} loop { val!(break) } while val!(false) {} val! { if a > 1 { out(1) } else { out(2) } } val!(out(9)); two!{} }
