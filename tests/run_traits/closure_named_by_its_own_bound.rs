// What a closure gets is told by an item that names the closure itself.
trait Ref<'a, F> { type Input; }
impl<'a, F> Ref<'a, F> for u32 { type Input = &'a u32; }
fn twice<F: for<'a> Fn(<u32 as Ref<'a, F>>::Input) -> u32>(f: F) -> u32 { f(&3) + f(&4) }
fn main() { println!("{}", twice(|n| n * 2)); }
