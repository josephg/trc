//@ old.rs
// Of edition 2021: what it makes is remembered by its place.
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro]
pub fn long(_: TokenStream) -> TokenStream {
    "{ let mut n = 0; n += 1; n += 2; n += 3; n += 4; n += 5; n += 6; n += 7; n += 8; n += 9; n }".parse().unwrap()
}
//@ main.rs: old
// edition: 2024
// What a macro of this crate makes in the next bodies comes to the same places, and was taken for 2021: there the
// temporaries of a tail are dropped later. (Fns with such a macro are read behind the others.)
struct Noisy(&'static str);
impl Noisy {
    fn len(&self) -> usize {
        self.0.len()
    }
}
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn shown(n: usize) -> usize {
    println!("shown {n}");
    n
}
macro_rules! length {
    ($x:expr) => {
        shown({ Noisy($x).len() })
    };
}
fn first(words: &[&'static str]) -> usize {
    let mut n = 0;
    for w in words {
        n += length!(w);
    }
    n
}
fn sum(words: &[&'static str]) -> i32 {
    let mut n = 0;
    for w in words {
        n += old::long!() + w.len() as i32;
    }
    n
}
fn second(words: &[&'static str]) -> usize {
    let mut n = 0;
    for w in words {
        n += length!(w);
        n *= 2;
    }
    n + old::long!()
}
fn main() {
    let words = ["one", "three"];
    println!("{} {} {}", first(&words), sum(&words), second(&words));
}
