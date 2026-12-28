// The impl of an auto trait may ask for what only follows from what a closure of the same fn returns.
trait Source { type Item; fn next(&mut self) -> Option<Self::Item>; }
trait TrySource { type Ok; type Error; }
impl<S: ?Sized + Source<Item = Result<T, E>>, T, E> TrySource for S { type Ok = T; type Error = E; }
struct Iter<I>(I);
impl<I: Iterator> Source for Iter<I> {
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> { self.0.next() }
}
struct Buffered<S>(S, *const u8, std::marker::PhantomPinned);
unsafe impl<S: TrySource> Send for Buffered<S> {}
impl<S: TrySource> Unpin for Buffered<S> where S::Ok: Into<u32> {}
struct Outer<T>(T, u8);
fn buffered<S>(s: S) -> Buffered<S> { Buffered(s, std::ptr::null(), std::marker::PhantomPinned) }
fn send<T: Send>(t: T) -> T { t }
fn unpin<T: Unpin>(t: T) -> T { t }
fn both(mut s: Buffered<impl Source<Item = Result<u8, String>> + Send>) -> u32 where { let mut n = 0; while let Some(Ok(x)) = s.0.next() { n += x as u32; } n }
fn hidden() -> impl Sized { buffered(Iter([1u8].into_iter().map(|b| Ok::<_, String>(b)))) }
fn main() {
    let numbers = || vec![1u8, 2, 3].into_iter();
    println!("{}", both(send(buffered(Iter(numbers().map(|b| Ok(b * 2)))))));
    let outer = unpin(Outer(buffered(Iter(numbers().map(|b| Ok::<_, String>(b)))), 1));
    let by_ref = send(move || outer.0 .0 .0.len() + outer.1 as usize);
    println!("{}", by_ref());
    let jobs = numbers().map(|b| Ok::<_, String>(b)).enumerate().map(|(i, b)| { let b = b?; Ok::<_, String>(b + i as u8) });
    println!("{}", both(unpin(send(buffered(Iter(jobs))))));
    let boxed: Box<dyn Fn() -> usize + Send> = { let s = buffered(Iter(numbers().map(|b| Err::<u8, _>(b)))); Box::new(move || { let s = &s; s.0 .0.len() }) };
    println!("{}", boxed());
    send(hidden());
}
