fn rec<T: Iterator>(mut it: T) { //~ ERROR
    if true { it.next(); } else { rec(&mut it) }
}
fn main() { rec(None::<()>.into_iter()) }
