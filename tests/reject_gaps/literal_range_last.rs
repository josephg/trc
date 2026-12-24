// That a literal does not fit is a lint: an error of types is told instead.
fn main() {
    let _: u8 = 256;
    let _: u8 = "text"; //~ ERROR
}
