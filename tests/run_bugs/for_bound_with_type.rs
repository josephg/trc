// Which impl it is depends on bounds with `for<..>` that also say what the associated type is, while a number has no type yet (rune).
trait Get<'a, T> { type Out; fn get(&self, t: &'a T) -> Self::Out; }
impl<'a> Get<'a, String> for i32 { type Out = usize; fn get(&self, t: &'a String) -> usize { t.len() + *self as usize } }
impl<'a> Get<'a, String> for u64 { type Out = u8; fn get(&self, t: &'a String) -> u8 { t.as_bytes()[*self as usize] } }
struct Size;
struct Byte;
struct W<T>(T);
trait Fun<K> { fn run(&self) -> u32; }
impl<T> Fun<Size> for W<T> where T: for<'a> Get<'a, String, Out = usize> { fn run(&self) -> u32 { self.0.get(&"abc".into()) as u32 } }
impl<T> Fun<Byte> for W<T> where T: for<'a> Get<'a, String, Out = u8> { fn run(&self) -> u32 { self.0.get(&"abc".into()) as u32 } }
fn run<F: Fun<K>, K>(f: F) -> u32 { f.run() }
fn main() {
    println!("{} {}", run(W(1)), run(W(1u64)));
    let _ = (Size, Byte);
}
