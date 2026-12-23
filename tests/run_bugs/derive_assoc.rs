// `derive(Clone)` for a field whose type is `Clone` because of what a bound says of an associated type.
use std::marker::PhantomData;
trait List { type Item; }
struct Vecs<A: List>(Vec<A::Item>);
impl<A: List> Clone for Vecs<A> where A::Item: Clone { fn clone(&self) -> Self { Vecs(self.0.clone()) } }
trait Store { type Stack: List<Item = u8>; }
#[derive(Clone)] struct One<S: Store> { stack: Vecs<S::Stack> }
trait Rows<T>: Sized { type Stack: List<Item = Row<T, Self>>; }
#[derive(Clone)] struct Row<T, S: Rows<T>>(T, PhantomData<S>);
#[derive(Clone)] struct Context<T, S: Rows<T>> { stack: Vecs<S::Stack>, open: bool }
#[derive(Clone)] struct L; impl List for L { type Item = u8; }
#[derive(Clone)] struct M; impl Store for M { type Stack = L; }
#[derive(Clone)] struct R; impl List for R { type Item = Row<String, N>; }
#[derive(Clone)] struct N; impl Rows<String> for N { type Stack = R; }
fn main() {
    let a = One::<M> { stack: Vecs(vec![1, 2]) };
    println!("{:?}", a.clone().stack.0);
    let c = Context::<String, N> { stack: Vecs(vec![Row("a".into(), PhantomData), Row("b".into(), PhantomData)]), open: true };
    let d = c.clone(); drop(c);
    for r in &d.stack.0 { print!("{} ", r.0); }
    println!("{}", d.open);
}
