// What the value of a `const` block borrows is there for ever, also of a type with a destructor and behind a `let` in
// there.
struct Noisy(i32);
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("dropped {}", self.0);
    }
}
const fn made(n: i32) -> Noisy {
    Noisy(n)
}
fn direct() -> &'static Noisy {
    const { &made(1) }
}
fn behind_let(_s: String) -> &'static Noisy {
    const {
        let f = made;
        &f(2)
    }
}
fn both(_s: String) -> (&'static Noisy, [&'static Noisy; 1]) {
    const { (&made(3), [&made(4)]) }
}
fn main() {
    let (a, b) = both(String::new());
    println!("{} {} {} {}", direct().0, behind_let(String::new()).0, a.0, b[0].0);
}
