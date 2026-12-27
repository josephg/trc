trait F { type A<'a>; type B<'a, U>; type N<'a, const N: usize>; }
fn body<T: F>() {
    let _: Option<T::A> = None; //~ ERROR
}
fn constant<T: F>() {
    let _: Option<<T as F>::N<3>> = None; //~ ERROR
}
fn type_of_two<T: F>() {
    let _: Option<<T as F>::B<u8>> = None; //~ ERROR
}
fn main() {}
