// What is said where a type does not implement a trait, some of which have words of their own.
struct Own(u8);
struct Inner;
struct Holds(Inner);
struct Gen<T>(T);
trait Mine<A> {}
fn eq<T: PartialEq>(_: T) {}
fn debug<T: std::fmt::Debug>(_: T) {}
fn show<T: std::fmt::Display>(_: T) {}
fn add<T: std::ops::Add<u8>>(_: T) {}
fn iterate<T: Iterator>(_: T) {}
fn mine<T: Mine<u8>>(_: T) {}
fn sync<T: Sync>(_: T) {}
fn free<T>(t: T) {
    debug(t)
}
fn main() {
    eq(Own(1));
    debug(Own(1));
    debug(Holds(Inner));
    debug(Gen(Inner));
    show(Own(1));
    add(Own(1));
    iterate(Own(1));
    iterate(1u8);
    mine(Own(1));
    mine(1u8);
    sync(std::cell::Cell::new(1u8));
    sync(std::cell::RefCell::new(1u8));
    for _ in Own(1) {}
}
