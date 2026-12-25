// A closure that calls a method of an object captures what the pointer to it leads to, not the pointer.
trait D { fn yes(&self) -> i32; }
impl D for i32 { fn yes(&self) -> i32 { *self } }
struct P<'a> { d: &'a dyn D, n: i32 }
impl<'a> P<'a> {
    fn maybe<T>(&mut self, f: impl FnOnce(&mut P) -> T) -> T { self.n += 1; f(self) }
    fn go(&mut self) -> i32 { self.maybe(|p| { p.n += 1; p.n + self.d.yes() }) }
}
fn later<'a>(d: &'a dyn D) -> impl Fn() -> i32 + 'a { || d.yes() }

fn main() {
    println!("{}", P { d: &5, n: 1 }.go());
    println!("{}", later(&7)());
}
