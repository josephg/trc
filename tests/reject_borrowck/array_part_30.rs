// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let m = [[N, N], [N, N]];
    let [.., [x, _]] = m;
    let [.., [y @ .., _]] = m; //~ ERROR
    drop(y);
}
fn main() {}
