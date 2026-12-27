// options: -W missing_docs
// An item in the body of a dead one is not told, what is in an `impl` or a module in there is; what is in a trait lacks
// its documentation once. rustc 1.101 says the same.
fn dead_with_item() {
    fn inner() {}
    inner();
}
fn dead_with_types() {
    struct S {
        f: u8,
    }
    enum E {
        A,
    }
    const K: u8 = 1;
    impl S {
        fn m(&self) {}
    }
    let _ = S { f: 1 };
}
fn dead_with_module() {
    mod m {
        pub fn a() {}
        fn b() {}
    }
}
const DEAD: u8 = {
    const fn in_const() -> u8 {
        1
    }
    in_const()
};
struct T;
impl T {
    fn m(&self) {
        fn in_method() {}
        in_method();
    }
}
pub fn live() {
    fn never() {}
    fn used() {
        fn deeper() {}
    }
    used();
}
pub trait Told {
    fn method(&self);
    fn function() {}
    const K: u8;
    type Of;
    /// Has one.
    fn documented();
}
