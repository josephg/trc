use std::rc::Rc;
fn main() {
    let x = Rc::new(1);
    *x = 2;
}
