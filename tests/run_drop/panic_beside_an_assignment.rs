// The value that `*this = ..` puts in its place is due only while the old one is dropped, not in a panic elsewhere in the fn.
#[derive(Default)] struct F(Vec<u32>, Vec<u8>); impl F { fn new() -> F { F(vec![1], vec![]) } }
impl Drop for F { fn drop(&mut self) { println!("drop F {:?}", self.0) } }
#[derive(Default)] enum A { #[default] None, Shared(F), Exclusive }
impl A {
    fn shared<T>(&mut self, n: &str) -> &mut F { match self { this @ Self::None => { *this = Self::Shared(F::new()); if let Self::Shared(a) = this { a } else { unreachable!() } } Self::Shared(a) => a, Self::Exclusive => panic!("{} in {}", std::any::type_name::<T>(), n) } }
    fn exclusive<T>(&mut self) { if !matches!(self, Self::None) { panic!("x") } *self = Self::Exclusive; }
}
fn main() {
    let r = std::panic::catch_unwind(|| { let mut a = A::default(); a.exclusive::<u8>(); a.shared::<u16>("m"); }); println!("{}", r.is_err());
    let r = std::panic::catch_unwind(|| { let mut a = A::default(); a.shared::<u8>("m"); a.exclusive::<u16>(); }); println!("{}", r.is_err());
    let r = std::panic::catch_unwind(|| { let mut a = A::default(); a.shared::<u8>("m"); a.shared::<u8>("m"); }); println!("{}", r.is_err());
}
