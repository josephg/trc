// Of two fn pointers that bind lifetimes one may stand for the other where the types in them vary the right way.
use std::cell::Cell;
struct Taking<'a>(fn(&'a u32) -> u32);
struct Having<'a>(&'a u32);
/// Each hangs on the other, and both vary as `&'a`.
struct Tree<'a>(&'a u32, Vec<Branch<'a>>);
struct Branch<'a>(Option<Box<Tree<'a>>>);
struct Unheld<'a, T>(std::marker::PhantomData<fn(T) -> &'a u32>, Cell<u32>);

fn same<T>(f: Option<T>) -> T {
    f.unwrap()
}
fn taking<'a>(a: Having<'a>, b: Having<'a>) -> Taking<'a> {
    let _ = a.0 + b.0;
    Taking(|n| *n + 1)
}
fn having<'a>(a: Taking<'a>, b: Taking<'a>) -> Having<'a> {
    const N: &u32 = &5;
    let _ = (a.0)(N) + (b.0)(N);
    Having(N)
}
fn grown<'a>(a: Tree<'a>, b: Tree<'a>) -> usize {
    (a.0 + b.0) as usize + a.1.len() + b.1.iter().filter(|b| b.0.is_some()).count()
}
fn unheld<'a>(a: Unheld<'a, &'static u32>, _: Unheld<'a, &'static u32>) -> u32 {
    a.1.get()
}
fn main() {
    let f = same::<for<'a, 'b> fn(Having<'a>, Having<'b>) -> Taking<'a>>(None.or(Some(
        taking as for<'a> fn(Having<'a>, Having<'a>) -> Taking<'a>,
    )));
    println!("{}", (f(Having(&1), Having(&2)).0)(&3));
    let g = same::<for<'a, 'b> fn(Taking<'a>, Taking<'b>) -> Having<'a>>(Some(
        having as for<'a> fn(Taking<'a>, Taking<'a>) -> Having<'a>,
    ));
    println!("{}", g(Taking(|n| *n), Taking(|n| *n)).0);
    let h = same::<for<'a, 'b> fn(Tree<'a>, Tree<'b>) -> usize>(Some(
        grown as for<'a> fn(Tree<'a>, Tree<'a>) -> usize,
    ));
    println!("{}", h(Tree(&1, vec![Branch(None)]), Tree(&2, vec![])));
    let i = same::<for<'a, 'b> fn(Unheld<'a, &'static u32>, Unheld<'b, &'static u32>) -> u32>(Some(
        unheld as for<'a> fn(Unheld<'a, &'static u32>, Unheld<'a, &'static u32>) -> u32,
    ));
    let one = || Unheld(std::marker::PhantomData, Cell::new(7));
    println!("{}", i(one(), one()));
}
