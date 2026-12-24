struct A;
impl Iterator for A {
    type Item = u32;
    fn next(&mut self) -> Option<u32> { None }
    fn advance_by(&mut self, _: usize) -> Result<(), std::num::NonZero<usize>> { Ok(()) } //~ ERROR
}
fn main() { A.next(); }
