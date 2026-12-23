// What a fn item returns as `impl Trait` has the bounds of that, also where an impl for the fn item asks for them.
trait A { fn a(&self) -> u8; } trait Id { type X; const N: u8 = 3; } trait More: Id {} impl Id for u32 { type X = u8; } impl More for u32 {}
impl<F: Fn() -> R, R: Id> A for F { fn a(&self) -> u8 { let _ = self(); R::N } }
fn b() -> impl Copy + More { 0u32 }
trait C { fn c(&self) -> u8; } impl<F: Fn() -> (u8, R), R: Clone> C for F { fn c(&self) -> u8 { self().1.clone(); 5 } }
fn d() -> (u8, impl Copy) { (1, 2u64) }
fn g<T: A>(t: T) -> u8 { t.a() }
trait Data { const D: u8; } impl<F, T> Data for F where F: FnOnce() -> T, T: Data { const D: u8 = T::D + 1; } impl Data for () { const D: u8 = 1; }
fn e() -> impl Data {} fn get<T: Data>(_: T) -> u8 { T::D }
fn main() {
    assert!(b.a() == 3 && g(b) == 3 && (&b as &dyn A).a() == 3);
    assert!(d.c() == 5 && get(e) == 2);
}
