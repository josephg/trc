extern "C" {
    fn a() -> i32
    pub fn b(); //~ ERROR
}
fn main() {}
