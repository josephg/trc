// `Box::new(..) as _`, where the target is known only later, and then a bound of the impl says what `I` is.
use std::marker::PhantomData;

trait Takes<I> {
    fn take(&self, x: I) -> usize;
}
struct Double;
impl Takes<u32> for Double {
    fn take(&self, x: u32) -> usize { x as usize * 2 }
}
struct With<S, I>(S, PhantomData<I>);
impl<S, I> With<S, I> {
    fn new(s: S) -> Self { With(s, PhantomData) }
}
trait Run {
    fn run(&self, x: u8) -> (usize, usize);
}
impl<S: Takes<I>, I: From<u8>> Run for With<S, I> {
    fn run(&self, x: u8) -> (usize, usize) { (self.0.take(I::from(x)), size_of::<I>()) }
}
fn make<S: Takes<I> + 'static, I: From<u8> + 'static>(s: Option<S>) -> Result<(u8, Box<dyn Run>), ()> {
    match s {
        Some(s) => {
            let b = Box::new(With::new(s)) as _;
            Ok((1, b))
        }
        None => Err(()),
    }
}
fn main() {
    let b = Box::new(With::new(Double)) as _;
    let pair: (u8, Box<dyn Run>) = (1, b);
    println!("{:?} {:?} {}", pair.1.run(3), make(Some(Double)).map(|x| x.1.run(4)), make(None::<Double>).is_err());
}
