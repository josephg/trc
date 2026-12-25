// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let [a, .., _] = l;
    let [r @ .., _] = l; //~ ERROR
    drop(r);
}
fn main() {}
