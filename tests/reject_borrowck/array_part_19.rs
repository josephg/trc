// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let [r @ ..] = l;
    drop(r);
    drop(l); //~ ERROR
}
fn main() {}
