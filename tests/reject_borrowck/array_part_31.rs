// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let p = [(N, N), (N, N)];
    let [(a, _), ..] = p;
    let [r @ .., _] = p; //~ ERROR
    drop(r);
}
fn main() {}
