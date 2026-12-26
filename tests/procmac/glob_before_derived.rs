// An item that waits for its derives goes before one of the same name that a glob brings, also for imports from
// elsewhere (starlark with the types of debugserver_types).
//@ m.rs
extern crate proc_macro; use proc_macro::*;
#[proc_macro_derive(Debug)] pub fn d(_: TokenStream) -> TokenStream { TokenStream::new() }
#[proc_macro_attribute] pub fn same(_: TokenStream, i: TokenStream) -> TokenStream { i }
//@ main.rs: m
mod types { pub struct Point; pub struct Other; pub fn call() -> u8 { 1 } }
mod adapter {
    use crate::types::*;
    pub mod inner {
        use crate::adapter::{Point, call};
        pub fn go() -> u8 { let p: Point = Point { x: 40 }; p.x + call() }
    }
    use std::fmt::Debug;
    #[derive(Debug, Clone)] pub struct Point { pub x: u8 }
    #[derive(Debug)] #[allow(dead_code)] struct Other(u8);
    #[m::same] pub(crate) fn call() -> u8 { 2 }
    pub fn all() -> (impl Debug, u8) { (Point { x: 1 }.clone(), call()) }
}
fn main() { println!("{} {:?}", adapter::inner::go(), adapter::all()); }
