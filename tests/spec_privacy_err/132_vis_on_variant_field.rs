// E0449: `pub` on a field of a variant
enum E {
    A { pub x: i32 }, //~
}
fn main() { let _e = E::A { x: 1 }; }
