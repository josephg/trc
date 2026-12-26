// What asks for the type that a value does not have stands beside it, or below.
struct Pair(u8, u8);
struct Held;
impl Held {
    fn take(&self, _: u8, _: &str) {}
    fn make(_: Vec<u8>) {}
}
trait Give {
    fn give(&self, _: bool) {}
}
impl Give for Held {}
fn plain<T>(_one: u8, _two: bool, _t: T) {}
fn after() -> u8 {
    if true {
        return "a";
    }
    1
}
fn param<T>(t: T) -> u8 {
    t
}
fn values() {
    let _: *mut u8 = std::ptr::null::<u8>();
    let (a, b) = 1u8;
}
fn patterns(x: u8) {
    match x {
        "a" => {}
        _ => {}
    }
    if let true = x {}
    for "s" in [1u8] {}
}
fn main() {
    plain(1, 2, 3);
    plain::<u8>("a", true, 3);
    Pair(1, "a");
    Held.take(1, 2);
    Held.give(1);
}
