// What the caller wrote is told there, also behind a macro of the library.
fn main() {
    println!(
        "{} {}",
        1,
        missing, //~ ERROR
    );
}
