// The only arm with a value, where `()` is wanted: its last expression is blamed, not the whole match.
fn number() -> u8 { 0 }
fn main() {
    match () {
        () => {
            number();
            number() //~ ERROR
        }
    }
}
