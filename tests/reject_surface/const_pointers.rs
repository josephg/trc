const fn same(a: *const u8, b: *const u8) -> bool {
    a == b //~ ERROR
}
const fn less(a: fn(), b: fn()) -> bool {
    a < b //~ ERROR
}
const fn number(a: *const u8) -> usize {
    a as usize //~ ERROR
}
const F: usize = main as usize; //~ ERROR
fn main() {}
