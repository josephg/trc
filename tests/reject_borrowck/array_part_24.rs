// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    match l { [a, ..] if c => drop(a), [_, r @ ..] => drop(r) } let [b, ..] = l; //~ ERROR
}
fn main() {}
