// `B<for<'a> fn(&'a u8)>` is a subtype of `B<fn(&u8)>`, so it has the methods of `impl<T> B<fn(T)>`.
struct B<T: ?Sized>(u8, T);
impl<T> B<fn(T) -> u8> { fn of_pointer(&self) -> u8 { self.0 } fn taken(self) -> u8 { self.0 + 1 } }
impl<T> B<dyn Fn(T) -> u8> { fn of_object(&self) -> u8 { self.0 + 10 } }
struct D(Box<B<dyn Fn(&u8) -> u8>>);
impl std::ops::Deref for D { type Target = B<dyn Fn(&u8) -> u8>; fn deref(&self) -> &Self::Target { &self.0 } }
fn read(x: &u8) -> u8 { *x }
fn main() {
    let b: B<fn(&u8) -> u8> = B(1, read);
    println!("{} {}", b.of_pointer(), (b.1)(&5));
    println!("{}", b.taken());
    println!("{}", D(Box::new(B(3, read))).of_object());
}
