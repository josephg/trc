// An impl of `Drop` may have parameters that only its bounds settle.
trait Trait { type Assoc; }
impl Trait for u8 { type Assoc = u16; }
struct A<T: Trait>(T);
impl<T: Trait<Assoc = U>, U> Drop for A<T> { fn drop(&mut self) { println!("A {}", size_of::<U>()); } }
struct B<T: Iterator>(Vec<T>, String);
impl<I, T: Iterator<Item = I>> Drop for B<T> { fn drop(&mut self) { for mut i in self.0.drain(..) { let x: Option<I> = i.next(); println!("B {} {}", x.is_some(), self.1); } } }
fn main() {
    let _a = A(1u8);
    drop(vec![B(vec![0..2, 0..0], "first".to_string())]);
    let _b: Box<B<std::str::Chars>> = Box::new(B(vec!["x".chars(), "".chars()], "second".to_string()));
}
