// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    if c { let [_, r @ ..] = l;
    } else { let [a, ..] = l;
    } let [_, s @ ..] = l; //~ ERROR
}
fn main() {}
