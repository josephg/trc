// Only a trait of edition 2015 may leave out the names of parameters.
trait Tr {
    fn a(u8); //~ ERROR expected one of `:`, `@`, or `|`
    fn b(x: u8, String) {} //~ ERROR expected one of `:`, `@`, or `|`
}
fn main() {}
