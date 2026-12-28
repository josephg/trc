// When the temporaries of a condition, a block value and of `&&` go, before edition 2024. By rustc.
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
impl D { fn get(&self) -> i32 { self.0 } }
fn g(_: &D, x: D) -> D { x }
fn two(_: D, _: D) -> bool { true }
fn tail() -> i32 { let _a = D(1); D(2).get() }
fn early(c: bool) -> bool { let _z = D(0); two(g(&D(1), D(2)), if c { return false } else { D(3) }) }
fn early1(c: bool) -> bool { let _z = D(0); let r = two(g(&D(1), D(2)), if c { return false } else { D(3) }); r }
fn m() -> i32 { let _x = D(1); match D(5).get() { 5 => 3, _ => 4 } }
fn guard(n: i32) -> i32 { let a = D(90); match D(n) { D(1) if D(50).get() == 3 => 1, x if x.0 == 2 => { drop(a); 4 } _ => 9 } }
fn elif(n: i32) -> i32 { let _o = D(60); let r = if let 1 = D(n).get() { 1 } else if let 2 = D(n + 10).get() - 10 { 2 } else { print!("else "); 3 }; print!("r "); r }
fn lp() { for i in 0..2 { let _i = D(i); D(i + 30).get(); if i == 1 { let _q = D(40); D(41).get() } else { D(42).get() }; } }
fn stmt() { let _p = D(7); if D(8).get() == 8 { print!("in "); } while D(9).get() == 1 {} }
fn first() {
    println!("{}", tail()); early(true); println!("early"); early1(true); println!("early1"); println!("{}", m());
    println!("{}", guard(1)); println!("{}", guard(2)); println!("{} {} {}", elif(1), elif(2), elif(3)); lp(); stmt(); println!();
}
impl D { fn ok(&self) -> bool { self.0 > 1 } }
fn peek(s: bool) -> bool { let _f = D(100); D(2).ok() && ((s && D(3).ok()) || D(4).ok()) && D(5).ok() }
fn ors() -> bool { let _f = D(100); D(1).ok() || D(0).ok() }
fn two_statements() { let _x = D(6).ok() && D(7).ok(); print!("; "); D(8).ok() && D(9).ok(); print!("; "); }
fn main() { first(); println!("{}", peek(true)); println!("{}", peek(false)); println!("{}", ors()); two_statements(); println!(); }
