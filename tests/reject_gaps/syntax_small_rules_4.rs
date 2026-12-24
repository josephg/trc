fn f(#[inline] a: u32) -> u32 { //~ ERROR
    a
}

fn main() {
    f(1);
}
