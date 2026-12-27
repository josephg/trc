// What a `cfg` cuts out of a `match` has to be Rust all the same.
fn main() {
    match 1 {
        #[cfg(any())]
        1 => (1, 2 [3, 4]), //~ ERROR expected one of
        _ => {}
    }
}
