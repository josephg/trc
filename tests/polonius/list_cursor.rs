// cannot assign to `list.0` because it is borrowed
// Which variant it is is read once, before the arms: in `None` the borrow is not in use any more.
struct Node {
    value: i32,
    rest: List,
}
struct List(Option<Box<Node>>);
fn cut(arg: &mut List, after: i32) {
    let mut list = arg;
    match &mut list.0 {
        Some(d) => {
            if d.value < after {
                list = &mut d.rest;
            }
        }
        None => (),
    }
    list.0 = None;
}
fn main() {
    let mut l = List(Some(Box::new(Node { value: 1, rest: List(Some(Box::new(Node { value: 2, rest: List(None) }))) })));
    cut(&mut l, 2);
    assert!(l.0.as_ref().unwrap().value == 1 && l.0.as_ref().unwrap().rest.0.is_none());
    cut(&mut l, 0);
    assert!(l.0.is_none());
}
