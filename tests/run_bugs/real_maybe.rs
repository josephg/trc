// Which impl fits a type that is not known in full: what one asks of `T` counts, `Copy` here, as soon as another part of the types says what `T` is.
#[derive(Debug)] struct N(u8);
trait E<A> { fn d() -> Self; fn n(&self) -> u32; }
struct W<T>(Vec<T>);
impl<T> E<T> for W<T> { fn d() -> Self { W(vec![]) } fn n(&self) -> u32 { std::mem::size_of::<T>() as u32 * 10 / std::mem::size_of::<&u8>() as u32 } }
impl<T: Copy> E<&T> for W<T> { fn d() -> Self { W(vec![]) } fn n(&self) -> u32 { 2 } }
fn e<A, V: E<A>>(_: A) -> V { V::d() }
fn main() {
    let v = vec![(1u8, String::from("a")), (2, String::from("b"))];
    let (a, b): (Vec<_>, Vec<_>) = v.iter().map(|f| (f.0, &f.1)).unzip();
    println!("{:?} {:?}", a, b);
    let (a, b): (Vec<_>, Vec<_>) = v.iter().map(|f| (Some(f.0), N(f.0))).unzip();
    println!("{:?} {:?}", a, b);
    let s = N(1);
    let w: W<_> = e(&s);
    println!("{} {}", w.0.len(), E::<&N>::n(&w));
}
