// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let p = [(1u8, N), (2, N)];
    let [r @ .., _] = p;
    let [(a, _), ..] = p; //~ ERROR
    drop(a);
}
fn main() {}
