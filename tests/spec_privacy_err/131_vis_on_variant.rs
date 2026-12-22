// E0449: `pub` on a variant
enum E {
    A,
    pub B, //~
}
fn main() { let _e = E::A; }
