// edition: 2024
// What the value of a constant refers to lives for ever, the result of a const fn too.
struct Foo { v: Vec<i32>, n: u32 }
impl Foo { const fn new(n: u32) -> Foo { Foo { v: Vec::new(), n } } }
static F: &Foo = &Foo::new(5);
const G: &[&Foo] = &[&Foo::new(1), &Foo::new(2)];
const fn id<T: Copy>(x: T) -> T { x }
const H: &u32 = &id(77);
const fn max(a: &[u32]) -> u32 { let mut m = 0; let mut i = 0; while i < a.len() { if a[i] > m { m = a[i] } i += 1 } m }
const M: u32 = max(&[3, 9, 4]);
struct W<T>(T);
impl<T> W<T> { const SIZE: usize = std::mem::size_of::<T>(); const NONE: Option<T> = None; const CHECK: () = assert!(Self::SIZE < 100); fn go(&self) -> usize { let () = Self::CHECK; Self::SIZE } }
static NAMES: [&str; 3] = ["a", "b", "c"];
static mut COUNT: u32 = 0;
const MSG: &str = concat!("x", 1, "y");
const fn div(a: i32, b: i32) -> Option<i32> { if b == 0 { None } else { Some(a / b) } }
const D: i32 = match div(9, 2) { Some(x) => x, None => panic!("no") };
fn arr() -> [u8; { const Q: usize = 2; Q * 3 }] { [1; M as usize - 3] }
fn main() {
    println!("{} {} {} {}", F.n, F.v.len(), G[0].n, G[1].n);
    println!("{} {} {} {}", H, M, W(5u16).go(), W::<String>::NONE.is_none());
    unsafe { COUNT += 1; let c = COUNT; println!("{} {} {}", c, NAMES[2], MSG); }
    println!("{} {:?}", D, arr());
}
