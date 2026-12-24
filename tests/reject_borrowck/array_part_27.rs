// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let m = [[N, N];
    1];
    let [[x, ..], ..] = m;
    let [r @ ..] = m; //~ ERROR
    drop(r);
}
fn main() {}
