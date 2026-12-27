// The result of `a + b` has no type before that of `b` is known, so no method can be called on it.
fn main() {
    let k = |a: u64, b| (a + b).count_ones(); //~ ERROR
    println!("{}", k(3, 4));
}
