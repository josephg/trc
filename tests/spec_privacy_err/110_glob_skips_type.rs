// E0425: a glob brings no private types
mod a { struct S; pub fn g() { let _s = S; } }
use a::*;
fn f(_: S) {} //~
fn main() { g(); }
