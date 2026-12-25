// E0508
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let b = &l;
    let [_, r @ ..] = *b; //~ ERROR
}
fn main() {}
