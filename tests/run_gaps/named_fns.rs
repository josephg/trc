// Fns with unsized arguments that are only named, where that is fine.
trait Tr { fn a(&self) -> usize; fn b<T>(&self) {} }
impl Tr for str { fn a(&self) -> usize { self.len() } }
fn f<T: ?Sized>() {}
fn g<T: ?Sized + ToString>(x: &T) -> String { let h = T::to_string; let _ = f::<T>; h(x) }
fn main() {
    let _ = f::<str>;
    let _ = <str as Tr>::b::<u8>;
    let (s, n) = (size_of_val::<str>, <str as Tr>::a);
    let c = <Box<str>>::clone;
    println!("{} {} {} {}", s("abc"), n("ab"), g("x"), c(&"boxed".into()));
}
