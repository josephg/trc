// What a `!` came to is a `!` where a method of it is called (rustc: METHOD_CALL_ON_DIVERGING_INFER_VAR).
#![allow(warnings)]
fn one(b: bool) -> u8 { if b { let x = return 3; x.clone(); } 1 }
fn two(b: bool) -> String { if b { let x = std::process::exit(1); let y = x; return y.to_string(); } "two".into() }
fn three(b: bool) -> u8 { if b { let x; x = panic!(); match x { _ => x.to_owned() }; } 3 }
fn four(b: bool) -> u8 { if b { let x = if b { return 1 } else { return 2 }; x.clone(); } 4 }
fn main() { let no = std::hint::black_box(false); println!("{} {} {} {} {} {}", one(no), one(!no), two(no), three(no), four(no), four(!no)); }
