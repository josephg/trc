fn pick(a: bool, b: bool) -> u8 {
    if a {
        1
    } else if b { //~ ERROR
        2
    }
}

fn main() {}
