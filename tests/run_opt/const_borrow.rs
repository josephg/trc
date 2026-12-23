// flags: -O -C debug-assertions=on
// Borrows of constants of a type parameter in a fn that is taken in: whether it is the constant or a copy of it depends on the type.
use std::cell::Cell;
trait Has { type V; const Z: Self::V; const W: Self::V; fn hit(v: &Self::V) -> u32; }
struct A; struct B;
impl Has for A { type V = Cell<u32>; const Z: Cell<u32> = Cell::new(5); const W: Cell<u32> = Cell::new(50); fn hit(v: &Cell<u32>) -> u32 { v.set(v.get() + 1); v.get() } }
impl Has for B { type V = u32; const Z: u32 = 7; const W: u32 = 70; fn hit(v: &u32) -> u32 { *v } }
fn twice<T: Has>(k: u32) -> u32 { let z = &T::Z; let w = &T::W; T::hit(z) * 1000 + T::hit(w) * 10 + T::hit(z) + k }
fn both(k: u32) -> [u32; 4] { let mut r = [0; 4]; let mut i = 0; while i < 2 { r[i] = twice::<A>(k + i as u32); r[i + 2] = twice::<B>(k); i += 1; } r }
fn same<T: PartialEq + Default>(a: T, z: &T) -> bool { a == *z || a == T::default() }
fn main() {
    println!("{:?} {:?}", both(1), both(2)); println!("{} {}", same(3u8, &3), same(1.5f32, &0.5));
    println!("{:?} {} {:e} {:?} {:.3}", 1.5f32, 0.1f64, 1234.5f32, f64::MIN_POSITIVE, 2.0f32 / 3.0);
}
