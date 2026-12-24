// E0596
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let k = N;
    let [_, ref mut r @ ..] = k; //~ ERROR
    r[0] = String::new();
}
fn main() {}
