// E0599: a variant that is off
enum E { A, #[cfg(off)] B }
fn main() {
    let _x = E::A;
    let _x = E::B; //~
}
