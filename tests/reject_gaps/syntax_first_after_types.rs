// The body with a wrong type comes first, the wrong syntax is in another fn.
fn early() -> u32 { "text" }

fn main() {
    let x = 1;
    match x { 1 2 => {} _ => {} } //~ ERROR
}
