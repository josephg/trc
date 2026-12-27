// `T: Sub` says `T: Super`, but not that the type given here is `Copy`: that is what has to be proved.
trait Super {
    type S: Copy;
}
trait Sub: Super {
    type A;
}
impl<T: Sub> Super for T {
    type S = T::A; //~ ERROR the trait bound `<T as Sub>::A: Copy` is not satisfied
}
fn main() {}
