// E0382
#![allow(warnings)]
const N: [String; 4] = [const { String::new() }; 4];
fn f(mut l: [String; 4], c: bool) {
    let m = [[N, N], [N, N]];
    let [r @ .., _] = m;
    let [.., [x, y @ ..]] = m;
    let [.., [z, ..]] = &m; //~ ERROR
}
fn main() {}
