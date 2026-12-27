struct P<T>(T);
impl<T> P<T> {
    const LEN: usize = std::mem::size_of::<T>();
    fn f(&self) -> usize {
        [9; Self::LEN].len() //~ ERROR
    }
}
fn main() {}
