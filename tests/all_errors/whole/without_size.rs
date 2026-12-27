// What rustc says of a type without a size depends on what it is for: each has notes and proposals of its own.
struct Tail<T: ?Sized>(u8, T);
struct Fields { name: str, tail: [u8] }
enum Variants { One(str), Two { two: [u8] } }
static TEXT: str = *"a";

fn result() -> Tail<str> { loop {} }
fn parameters(a: str, b: [u8], c: Tail<[u8]>) {}
fn variables(text: &str, bytes: &[u8]) {
    let a: str = *text;
    let b = bytes[1..];
}
fn take<T>(_: T) {}
fn arguments(text: &str) {
    take(*text);
}

fn main() {}
