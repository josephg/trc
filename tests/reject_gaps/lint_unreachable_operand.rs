//! What an operand that leaves makes useless.
#![deny(unreachable_code)]
#![allow(dead_code, unused_variables)]
struct S;
impl std::ops::Add<!> for S { type Output = u8; fn add(self, _: !) -> u8 { 1 } }
fn a(b: bool) { let _ = b && return; }
fn c() {
    while { return } { //~ ERROR unreachable block in `if` or `while` expression
        println!();
    }
}
fn d() { if { return } {} } //~ ERROR unreachable block in `if` or `while` expression
fn e() -> u8 { return { return 1 }; } //~ ERROR unreachable expression
fn f() -> i32 { let _ = S + return 2; } //~ ERROR unreachable expression
fn main() {}
