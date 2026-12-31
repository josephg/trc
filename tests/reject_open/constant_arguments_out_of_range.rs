fn f<const N: u8>() -> u8 { N }
fn main() {
    f::<300>(); //~ ERROR literal out of range for `u8`
    f::<255>();
}
