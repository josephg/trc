// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let p = [(N, N), (N, N)];
    let [r @ .., _] = p;
    let [(_, b), ..] = p; //~ ERROR
    drop(b);
}
fn main() {}
