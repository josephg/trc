// All of a value is marked, or all of what gives it, whatever token the error came up at.
trait Told { fn told(&self) {} }
struct Untold;
fn of_trait(untold: Untold) {
    Told::told(&untold);
}
fn made<T: Told>() -> T { loop {} }
fn from_the_result() {
    let _: Untold = made();
}
fn cast() {
    let _: &dyn Told = &5u8;
}
fn question() -> Option<u8> {
    question_of()?;
    None
}
fn question_of() -> u8 { 1 }
struct Sized4<const N: u8>;
fn constants() {
    let _: Sized4<true>;
}
impl Clone for Untold { fn clone(&self) -> Untold { Untold } }
impl Clone for Untold { fn clone(&self) -> Untold { Untold } }

fn main() {}
