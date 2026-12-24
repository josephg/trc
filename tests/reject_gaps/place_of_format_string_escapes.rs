// The same with escapes before it.
fn main() {
    println!(
        "\x41\u{42}\n\
 {} |", //~ ERROR
    );
}
