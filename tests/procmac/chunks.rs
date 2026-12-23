// A file that is read in chunks, each with calls of macros.
//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
static N: AtomicU32 = AtomicU32::new(0);
#[proc_macro_attribute]
pub fn same(_: TokenStream, item: TokenStream) -> TokenStream { N.fetch_add(1, Relaxed); item }
#[proc_macro]
pub fn count(_: TokenStream) -> TokenStream { format!("{}", N.fetch_add(1, Relaxed)).parse().unwrap() }
//@ env
CHUNK=200
//@ main.rs: m
use m::{count, same};
#[same]
pub fn f1(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 1 + count!()
}
#[same]
pub fn f2(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 2 + count!()
}
#[same]
pub fn f3(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 3 + count!()
}
#[same]
pub fn f4(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 4 + count!()
}
#[same]
pub fn f5(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 5 + count!()
}
mod a {
    use m::{count, same};
    pub mod b {
        use m::{count, same};
        #[same]
        pub fn f6(x: u32) -> u32 {
            // A comment, so that the file is long.
            x * 6 + count!()
        }
        #[same]
        pub fn f7(x: u32) -> u32 {
            // A comment, so that the file is long.
            x * 7 + count!()
        }
        #[same]
        pub fn f8(x: u32) -> u32 {
            // A comment, so that the file is long.
            x * 8 + count!()
        }
        #[same]
        pub fn f9(x: u32) -> u32 {
            // A comment, so that the file is long.
            x * 9 + count!()
        }
        #[same]
        pub fn f10(x: u32) -> u32 {
            // A comment, so that the file is long.
            x * 10 + count!()
        }
    }
    #[same]
    pub fn f11(x: u32) -> u32 {
        // A comment, so that the file is long.
        x * 11 + count!()
    }
    #[same]
    pub fn f12(x: u32) -> u32 {
        // A comment, so that the file is long.
        x * 12 + count!()
    }
    #[same]
    pub fn f13(x: u32) -> u32 {
        // A comment, so that the file is long.
        x * 13 + count!()
    }
    #[same]
    pub fn f14(x: u32) -> u32 {
        // A comment, so that the file is long.
        x * 14 + count!()
    }
    #[same]
    pub fn f15(x: u32) -> u32 {
        // A comment, so that the file is long.
        x * 15 + count!()
    }
}
#[same]
pub fn f16(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 16 + count!()
}
#[same]
pub fn f17(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 17 + count!()
}
#[same]
pub fn f18(x: u32) -> u32 {
    // A comment, so that the file is long.
    x * 18 + count!()
}
fn main() { println!("{:?}", [f1(100), f2(200), f3(300), f4(400), f5(500), a::b::f6(600), a::b::f7(700), a::b::f8(800), a::b::f9(900), a::b::f10(1000), a::f11(1100), a::f12(1200), a::f13(1300), a::f14(1400), a::f15(1500), f16(1600), f17(1700), f18(1800)]); }
