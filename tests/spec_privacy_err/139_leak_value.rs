// -: a value whose type is private where it is used
mod a {
    struct P;
    pub fn make() -> P { P }
}
fn main() {
    a::make(); //~
}
