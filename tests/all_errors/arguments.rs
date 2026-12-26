// Several wrong arguments of one call are one error; one alone is told where it stands.
struct T(u8, u8);
enum E {
    V(u8, u8),
}
impl T {
    fn m(&self, _: u8, _: u8) {}
    fn n(_: u8, _: u8) {}
}
struct Q<A>(A);
impl<A> Q<A> {
    fn n(_: u8, _: A) {}
}
mod x {
    pub fn f(_: u8, _: u8) {}
}

fn all(t: T, p: fn(u8, u8)) {
    x::f("a", "b");
    T("a", "b");
    E::V("a", "b");
    t.m("a", "b");
    T::m(&t, "a", "b");
    T::n("a", "b");
    Q::<u8>::n("a", "b");
    <Q<u8>>::n("a", "b");
    let c = |_: u8, _: u8| {};
    c("a", "b");
    p("a", "b");
}

fn one(t: T) {
    t.m("a", 1);
    x::f(1, "b");
    x::f("a", x::f("b", 1));
    x::f::<>({ "a" }, 1);
    x::f(if true { "a" } else { "b" }, "c");
    let _ = Some("a", "b");
}

fn main() {
    all(T(1, 2), |_, _| {});
    one(T(1, 2));
}
