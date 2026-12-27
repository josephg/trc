extern "C" {
    fn a() -> i32 //~ ERROR
    pub fn b();
}
fn main() {}
