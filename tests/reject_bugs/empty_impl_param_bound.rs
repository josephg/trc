struct Only<T: Copy>(T);
impl<T: Clone> Only<T> {}
fn main() {}
