// `derive(Clone, Copy)` asks a type like `S::Item` in a field to be that, too. Without this a `String` was copied and
// freed twice.
trait Has {
    type Item;
}
impl Has for u8 {
    type Item = String;
}
struct Plain;
impl Has for u16 {
    type Item = Plain;
}
#[derive(Clone, Copy)]
struct Direct<S: Has>(S::Item);
#[derive(Clone)]
struct Nested<S: Has> {
    of: Vec<(S::Item, u8)>,
}
#[derive(Clone, Copy)]
struct Marked<S: Has>(std::marker::PhantomData<S::Item>);
fn copied() {
    let a = Direct::<u8>(String::new());
    let b = a;
    let c = a; //~ ERROR use of moved value: `a`
    drop((b.0, c.0));
}
fn copy<T: Copy>(_: &T) {}
fn clone<T: Clone>(_: &T) {}
fn asked() {
    copy(&Marked::<u8>(std::marker::PhantomData)); //~ ERROR the trait bound `String: Copy` is not satisfied
    clone(&Nested::<u16> { of: vec![] }); //~ ERROR the trait bound `Plain: Clone` is not satisfied
    clone(&std::iter::once(Plain).peekable()); //~ ERROR is not satisfied
}
fn generic<S: Has + Copy>(d: Direct<S>) {
    copy(&d); //~ ERROR is not satisfied
}
fn main() {
    copied();
    asked();
    generic(Direct::<u16>(Plain));
}
