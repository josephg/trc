#![allow(unused_macros)]
macro_rules! m { () => { 41 } }
macro_rules! made { ($n:ident) => { fn $n() -> i32 { 51 } } }
