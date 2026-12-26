// Each declaration is checked for itself: one that is wrong hides none of the others, nor the bodies.
use std::collections::Nowhere;
use std::fmt::Debug;

struct Copies<T: Copy>(T);

struct Fields {
    first: Copies<String>,
    second: Copies<Vec<u8>>,
    third: Missing,
    fourth: &u8,
}

enum Tree {
    Leaf,
    Node(Tree),
}

struct Unused<T>(u8);

type Alias = &'gone u8;

const TEXT: u32 = "text";
static LENGTH: Unknown = 3;

fn parameters(a: Copies<String>, b: Copies<Vec<i32>>) -> &'nowhere str {
    ""
}

impl Copies<String> {}

fn main() {
    let number: u8 = "";
}
