// The elements of a tuple in a condition live in a scope of their own: they go before the temporaries of the condition
// that were made after them, when one of these panics. The result of an operator is one, too.
struct D(i32);
impl Drop for D {
    fn drop(&mut self) {
        print!("{} ", self.0);
    }
}
struct Op<T>(T);
impl<T, U> std::ops::Add<U> for Op<T> {
    type Output = T;
    fn add(self, _: U) -> T {
        self.0
    }
}
fn pair() -> (D, D) {
    (D(1), D(2))
}
fn boom() -> bool {
    std::panic::resume_unwind(Box::new(0))
}
fn shown(name: &str, f: fn()) {
    print!("{name}: ");
    println!("{}", std::panic::catch_unwind(f).is_err());
}

fn main() {
    shown("tuple", || if (Op(D(7)) + D(8), match pair() { _ => (boom(), D(3)) }).1.1.0 > 3 {});
    shown("bracket", || if ((Op(D(7)) + D(8)), match pair() { _ => (boom(), D(3)) }).1.1.0 > 3 {});
    shown("guard", || match 1 {
        _ if (Op(D(7)) + 1, match pair() { (a, ref b) if boom() => D(3), _ => D(4) }).1.0 > 3 => {}
        _ => {}
    });
    shown("value", || if (D(7), match pair() { _ => (boom(), D(3)) }).1.1.0 > 3 {});
    shown("no tuple", || if (Op(D(7)) + match pair() { _ => (boom(), D(3)) }).0 > 3 {});
}
