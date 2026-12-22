// E0599: a variant that is off, in a pattern
enum E { A, #[cfg(off)] B }
fn main() {
    match E::A {
        E::A => {}
        E::B => {} //~
    }
}
