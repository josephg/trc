use std::any::TypeId;
fn of<T: 'static>(_: T) -> TypeId { TypeId::of::<T>() }
fn a(x: &u8) -> &u8 { x }
fn b<'a>(x: &'a u8, _: &u8) -> &'a u8 { x }
fn c(_: &'static u8) {}
fn d<T>(t: T) -> T { t }
fn e<'a, 'b, T>(_: &'a T, _: &mut Vec<&'b T>) -> Option<&'a T> { None }
struct S<'a>(&'a u8);
impl<'a> S<'a> { fn f(&self, _: &'a u8) -> &u8 { self.0 } fn g(self: &Self, x: &u8) -> &u8 { let _ = x; self.0 } }
fn h(s: S, _: std::cell::Ref<'_, u8>) -> u8 { *s.0 }
fn i(f: &dyn Fn(&u8) -> &u8, _: Box<dyn Fn(&u8)>) { f(&1); }
fn one<T>(v: [T; 2]) -> T { let [a, _] = v; a }
fn main() {
    println!("{}", of(one([a, a as fn(&u8) -> &u8])) == TypeId::of::<fn(&u8) -> &u8>());
    println!("{}", of(a as fn(_) -> _) == TypeId::of::<fn(&u8) -> &u8>());
    println!("{}", of(b as for<'x, 'y> fn(&'y u8, &'x u8) -> &'y u8) == TypeId::of::<for<'a> fn(&'a u8, &u8) -> &'a u8>());
    let c2: fn(&'static u8) = c; println!("{}", of(c2) == TypeId::of::<fn(&u8)>());
    fn other(_: &'static u8) {}
    println!("{}", of(one([c, other])) == TypeId::of::<fn(&'static u8)>());
    println!("{}", of(one([S::<'static>::f, S::g])) == TypeId::of::<for<'a> fn(&'a S<'static>, &'static u8) -> &'a u8>());
    fn j(s: S, _: std::cell::Ref<'_, u8>) -> u8 { *s.0 + 1 }
    println!("{}", of(one([h, j])) == TypeId::of::<fn(S<'_>, std::cell::Ref<u8>) -> u8>());
    fn k(_: &dyn Fn(&u8) -> &u8, _: Box<dyn Fn(&u8)>) {}
    println!("{}", of(one([i, k])) == TypeId::of::<for<'a> fn(&'a (dyn for<'b> Fn(&'b u8) -> &'b u8 + 'a), Box<dyn for<'c> Fn(&'c u8) + 'static>)>());
}
