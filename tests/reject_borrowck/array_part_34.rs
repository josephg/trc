// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let b = Box::new(l);
    let [_, r @ ..] = *b;
    let [.., a] = *b; //~ ERROR
    drop(a);
}
fn main() {}
