// The line within a string, raw or with escapes.
fn main() {
    println!(
        r#"
    }"# //~ ERROR
    );
}
