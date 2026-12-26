fn f(n: u8) -> bool {
    if n == 3 {
        return true;
    }
    /// A comment about nothing.
    else { //~ ERROR
        return false;
    }
}
fn main() {
    f(1);
}
