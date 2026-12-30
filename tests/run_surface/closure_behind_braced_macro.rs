// A macro with braces that begins a statement ends it: what follows is a new one.
macro_rules! unit {
    () => {
        { () }
    };
}
trait Trait<'a> {
    fn n(&self) -> u8 {
        7
    }
}
impl Trait<'_> for u8 {}
// Raw pointers to objects may be cast whatever lifetimes the objects have.
fn away<'a>(x: *const dyn for<'b> Trait<'b>) -> *const dyn Trait<'a> {
    x as _
}
fn main() {
    let f: fn(i32) -> i32 = { unit! {} |x| x + 1 };
    println!("{}", f(2));
    println!("{}", unsafe { &*away(&3u8) }.n());
}
