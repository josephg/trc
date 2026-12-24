// The call is told, not the argument that is missing or too many.
fn add(a: u8, b: u8) -> u8 {
    a + b
}

fn main() {
    let x = add( //~ ERROR
        1,
    );
    let y = add( //~ ERROR
        1,
        2,
        3,
    );
}
