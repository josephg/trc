#!/usr/bin/env a line for the shell
//! Each file may have a BOM, a first line for the shell, inner attributes and docs.
#![allow(dead_code)]
extern "C" { fn putchar(c: i32) -> i32; }
pub fn p(n: i32) { if n > 9 { p(n / 10); } unsafe { putchar(48 + n % 10); } }
mod a; mod b; mod c; mod d; mod e;
fn main() { p(a::f()); p(b::f()); p(c::f()); p(d::f()); p(e::f()); }
