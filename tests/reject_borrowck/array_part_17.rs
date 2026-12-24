// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let [a, b, c, d, r @ ..] = l;
    let [e, f, g, h] = l; //~ ERROR
}
fn main() {}
