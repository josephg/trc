// What is not Rust in a block ends that block only: the rest of the file is looked at like any other.
fn first() {
    let known: u8 = "before it";
    let x = 1 2;
    let lost: u8 = "behind it";
}

fn closure() {
    let c = |x: u8| { x y };
    c("");
    let known: u8 = "behind the closure";
}

fn other() -> u8 {
    "another fn"
}

fn main() {
    let other: u16 = other();
    missing();
}
