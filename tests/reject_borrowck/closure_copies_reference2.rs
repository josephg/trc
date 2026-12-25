// E0506
fn main() {
    let (mut s, other) = ("one", "three");
    let old = || { let t = s; t.len() };
    s = other; //~ ERROR
    println!("{} {s}", old());
}
