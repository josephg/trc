struct Struct<const N: i128>(pub [u8; N]); //~ ERROR the constant `N` is not of type `usize`
fn function(value: Struct<3>) -> u8 {
    value.0[0]
}
fn main() {}
