// E0594
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let k = N;
    let [_, r @ ..] = k;
    r[0] = String::new(); //~ ERROR
}
fn main() {}
