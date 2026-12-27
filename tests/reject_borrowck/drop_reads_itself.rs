// A value with a destructor that holds a pointer to itself, through a `Cell`: its `drop` would read itself while it is being dropped.
use std::cell::Cell;
struct N<'a>(Cell<Option<&'a N<'a>>>, Vec<u8>);
impl<'a> Drop for N<'a> {
    fn drop(&mut self) {
        if let Some(n) = self.0.get() {
            println!("{:?}", n.1);
        }
    }
}
fn main() {
    let n = N(Cell::new(None), vec![1, 2]);
    n.0.set(Some(&n)); //~ ERROR
}
