// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let [_, _, r @ ..] = l;
    let [ref s @ .., _] = l; //~ ERROR
    drop(s);
}
fn main() {}
