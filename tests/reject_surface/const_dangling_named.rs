const A: *const u32 = { //~ ERROR
    let x = 42;
    &x
};
fn main() {}
