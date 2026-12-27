// The `>` of the `>=` ends the arguments: this is an assignment, not a comparison.
fn main() {
    let n = None::<u8>=None::<u8>; //~ ERROR refutable pattern in assignment
    let _ = n;
}
