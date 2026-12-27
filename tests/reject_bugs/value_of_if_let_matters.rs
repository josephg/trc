// edition: 2021
// Not only what the condition leaves behind matters, but also the value itself, moved into the pattern or not.
#![deny(if_let_rescope)]

struct Loud(u32);
impl Drop for Loud {
    fn drop(&mut self) {}
}
enum Tree {
    Group(Loud),
    Leaf(u32),
}
fn find() -> Option<Tree> {
    None
}

fn main() {
    if let Some(Tree::Leaf(x)) = find() { //~ ERROR
        drop(x);
    } else {
    }
    if let Some(tree) = find() { //~ ERROR
        drop(tree);
    } else {
    }
    if let (Some(tree), 1) = (find(), 1) { //~ ERROR
        drop(tree);
    } else {
    }
    if let Some(tree) = find() {
        drop(tree);
    }
    let place = find();
    if let Some(Tree::Group(loud)) = place {
        drop(loud);
    } else {
    }
    while let Some(tree) = find() {
        drop(tree);
    }
    if let Some(x) = Some(vec![1]) {
        drop(x);
    } else {
    }
}
