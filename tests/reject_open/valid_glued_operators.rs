// The first `>` ends the arguments, what is left is the operator. `skip_angles` steps over all of the `>>`.
fn main() {
    assert!(!(None::<u8>>None::<u8>));
    assert!(None::<u8>>=None::<u8>);
}
