#![feature(trivial_clone)]
fn n<T: std::clone::TrivialClone>(_: T) {}
#[derive(Clone)] struct Only(u8);
#[derive(Copy)] struct ByHand(u8);
impl Clone for ByHand { fn clone(&self) -> Self { *self } }
#[derive(Clone, Copy)] struct Generic<T>(T);
fn any<T: Copy>(t: T) {
    n((1, t)); //~ ERROR
}
fn of_a_string(s: String) {
    n(move || s.len()); //~ ERROR
}
fn of_one_by_hand(h: ByHand) {
    n(move || { let h = h; h.0 }); //~ ERROR
}
fn main() {
    n(Only(1)); //~ ERROR
    n(ByHand(1)); //~ ERROR
    n(Generic(1)); //~ ERROR
    n((1, String::new())); //~ ERROR
    n([(ByHand(1), 2)]); //~ ERROR
    n(&mut 1); //~ ERROR
}
