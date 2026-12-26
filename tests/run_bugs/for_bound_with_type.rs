// Several impls are left whose bounds with `for<..>` also say what an associated type is; what comes later tells which one it is (rune).
trait Get<'a, T> { type Out; fn get(&self, t: &'a T) -> Self::Out; }
impl<'a> Get<'a, String> for i32 { type Out = usize; fn get(&self, t: &'a String) -> usize { t.len() + *self as usize } }
impl<'a> Get<'a, String> for u64 { type Out = u8; fn get(&self, t: &'a String) -> u8 { t.as_bytes()[*self as usize] } }
struct Size;
struct Byte;
trait Fun<K> { fn run(&self) -> u32; }
impl<F, R> Fun<(R, Size)> for F where F: Fn() -> R, R: for<'a> Get<'a, String, Out = usize> { fn run(&self) -> u32 { self().get(&"abc".into()) as u32 } }
impl<F, R> Fun<(R, Byte)> for F where F: Fn() -> R, R: for<'a> Get<'a, String, Out = u8> { fn run(&self) -> u32 { self().get(&"abc".into()) as u32 } }
trait Is<T> {}
impl Is<Size> for u8 {}
impl Is<Byte> for u16 {}
trait Tell<R, K> { fn tell(&self) -> R; }
impl<F, Q: Is<Size>> Tell<i32, (Q, Size)> for F where F: Fn() -> Q { fn tell(&self) -> i32 { 1 } }
impl<F, Q: Is<Byte>> Tell<u64, (Q, Byte)> for F where F: Fn() -> Q { fn tell(&self) -> u64 { 2 } }
fn both<F, G, R, K, L>(f: F, g: G) -> u32 where F: Fun<K>, F: Fn() -> R, G: Tell<R, L> { g.tell(); f.run() }
fn main() {
    println!("{} {}", both(|| Default::default(), || 1u8), both(|| Default::default(), || 1u16));
    let _ = (Size, Byte);
}
