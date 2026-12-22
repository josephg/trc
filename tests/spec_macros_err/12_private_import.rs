// E0603: a plain `use` in another module is private
mod a {
    macro_rules! m {
        () => { 1 };
    }
    use m;
    pub fn f() -> i64 {
        self::m!()
    }
}
fn main() {
    a::f();
    a::m!();
}
