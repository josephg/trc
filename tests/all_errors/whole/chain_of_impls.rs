// What stands between a bound and the type that lacks a trait: impls with the bound of each, what a `derive` made, and
// types that hold others. Of a value that is written there the part is marked that lacks it.
trait Missing {}
trait Asked {}
struct A<T>(T);
struct B<T>(T);
struct C<T>(T);
impl<T: Missing> Asked for A<T> {}
impl<T: Asked> Asked for B<T> {}
impl<T: Asked> Asked for C<T> {}
fn asks<T: Asked>(_: T) {}
fn of_impls() {
    asks(A(1u8));
    asks(C(B(A(1u8))));
}

trait Whole {}
impl<T> Whole for T where T: Copy + Missing {}
fn whole<T: Whole>(_: T) {}
fn of_another_trait() {
    whole(1u8);
}

struct Holds<T> { other: u8, value: T }
struct Outer(Holds<*const u8>);
fn send<T: Send>(_: T) {}
fn of_types(outer: Outer) {
    send(outer);
}

struct Plain;
fn clone<T: Clone>(_: T) {}
fn lent(list: Vec<Option<Plain>>) {
    clone(list);
}

fn main() {}
