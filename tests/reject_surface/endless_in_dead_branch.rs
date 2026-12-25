fn rec<T: Iterator>(mut it: T) {
    if true { it.next(); } else { rec(&mut it) } //~ ERROR reached the recursion limit while instantiating
}
fn main() { rec(None::<()>.into_iter()) }
