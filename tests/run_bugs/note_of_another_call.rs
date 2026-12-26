// The last call in `leaves` has a parameter whose type is known, of a fn with bounds; the first one in `first` is of a
// fn without any. What the borrow checker noted for the one call is not of the other (wesl).
use std::iter::once;

struct Leaf(u32);
struct Tree {
    first: Leaf,
    rest: Vec<Leaf>,
}
trait Visit<T> {
    fn visit(&mut self) -> Vec<&mut T>;
}
impl Visit<Leaf> for Leaf {
    fn visit(&mut self) -> Vec<&mut Leaf> {
        vec![self]
    }
}
fn visit<'a, T: Visit<U>, U: 'a>(x: &'a mut T) -> impl Iterator<Item = &'a mut U> {
    x.visit().into_iter()
}
fn leaves(tree: &mut Tree) -> impl Iterator<Item = &mut Leaf> {
    let rest: &mut Vec<Leaf> = &mut tree.rest;
    once(rest).flat_map(|x| x.into_iter()).flat_map(|x| visit::<Leaf, Leaf>(x))
}
fn first(tree: &mut Tree) -> impl Iterator<Item = &mut Leaf> {
    let root: &mut Tree = tree;
    once(root).map(|x| &mut x.first)
}
fn main() {
    let mut tree = Tree { first: Leaf(1), rest: vec![Leaf(2), Leaf(3)] };
    leaves(&mut tree).for_each(|leaf| leaf.0 *= 10);
    first(&mut tree).for_each(|leaf| leaf.0 += 5);
    println!("{} {} {}", tree.first.0, tree.rest[0].0, tree.rest[1].0);
}
