trait Named {}
impl Named for u32 {}
fn main() {
    // It is an `i32` in the end.
    let x = 300;
    let _ = &x as &dyn Named; //~ ERROR
}
