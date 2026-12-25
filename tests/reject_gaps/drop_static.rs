struct Wrap<T>(T);
impl<T: 'static> Drop for Wrap<T> { //~ ERROR
    fn drop(&mut self) {}
}

fn main() {}
