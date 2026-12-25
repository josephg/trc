// A signature with a length that has to be computed is read twice. That a type in it is private was noted at the first time, in the word that holds the
// module in which the method is visible, and the second time that was a module 2^31: found as a crash in a real crate.
mod m {
    const N: usize = size();
    const fn size() -> usize { 4 }
    struct Hidden([u8; N]);
    pub struct Key;
    impl Key {
        fn sum(&self, h: &Hidden, more: [u8; N]) -> u32 { h.0.iter().chain(&more).map(|x| *x as u32).sum() }
        pub fn all(&self) -> u32 { self.sum(&Hidden([1; N]), [2; N]) }
    }
}
fn main() { println!("{}", m::Key.all()); }
