// Types of every shape: without size, fieldless enums, arrays, recursive ones behind pointers, unusual owners.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; fn free(p: *mut u8); }
fn w(s: &str) { let mut i = 0; while i < s.len() { unsafe { putchar(s.as_bytes()[i] as i32); } i += 1; } }
fn num(n: i32) { if n < 0 { w("-"); num(-n); return; } if n >= 10 { num(n / 10); } unsafe { putchar(48 + n % 10); } }
struct D(i32);
impl Drop for D { fn drop(&mut self) { num(self.0); w(" "); } }
struct Z;
impl Drop for Z { fn drop(&mut self) { w("z "); } }
struct ZZ { a: Z, b: (), c: Z }
struct Y {}
impl Drop for Y { fn drop(&mut self) { w("y "); } }
enum C { Red, Green = 7, Blue }
impl Drop for C { fn drop(&mut self) { match self { C::Red => w("r "), C::Green => w("g "), C::Blue => w("b ") } } }
enum One { Only(D, Z) }
enum Big { A, B(u8, D, u64), C { x: [D; 2], y: Z }, E(One), F(i32) }
struct Bx<T> { p: *mut T }
impl<T> Bx<T> {
    fn new(t: T) -> Bx<T> { unsafe { let p = malloc(core::mem::size_of::<T>() + 1) as *mut T; p.write(t); Bx { p } } }
    fn get(&self) -> &T { unsafe { &*self.p } }
    fn take(self) -> T { unsafe { let t = self.p.read(); let q = self.p; (&raw_owner(self)).nothing(); let _ = q; t } }
}
struct Raw<T>(*mut T);
impl<T> Raw<T> { fn nothing(&self) {} }
fn raw_owner<T>(b: Bx<T>) -> Raw<T> { let mut b = b; let r = Raw(b.p); b.p = 0 as *mut T; r }
impl<T> Drop for Bx<T> { fn drop(&mut self) { if !self.p.is_null() { unsafe { let _t = self.p.read(); free(self.p as *mut u8); } } } }
enum List { Nil, Cons(i32, Bx<List>) }
struct Node { v: D, l: Opt<Bx<Node>>, r: Opt<Bx<Node>> }
enum Opt<T> { None, Some(T) }
fn tree(n: i32) -> Opt<Bx<Node>> { if n == 0 { Opt::None } else { Opt::Some(Bx::new(Node { v: D(n), l: tree(n - 1), r: tree(n / 2) })) } }
struct Many { a: [[D; 2]; 2], b: [Z; 3], c: [D; 0], d: (D, (Z, D)), e: [(D, i8); 2] }
fn id<T>(t: T) -> T { t }
fn two<T, U>(a: T, b: U) -> (U, T) { (b, a) }
fn some<T>(t: T, yes: bool) -> Opt<T> { if yes { return Opt::Some(t); } Opt::None }
fn z(_: Z, z: Z) -> Z { w("in "); z }
trait Shape { const N: D; fn area(&self) -> i32; fn eat(self) -> i32 where Self: Sized { self.area() } fn make() -> Self; }
impl Shape for Z { const N: D = D(70); fn area(&self) -> i32 { 3 } fn make() -> Z { Z } }
impl Shape for D { const N: D = D(71); fn area(&self) -> i32 { self.0 } fn make() -> D { D(72) } }
fn gen<T: Shape>() -> i32 { let a = T::make(); let _b = [T::make(), T::make()]; let _n = T::N; let r = &T::N; r.0 + a.eat() }
fn copyable<T: Copy>(t: T) -> (T, T) { let a = t; let _c = a; (t, a) }
fn swap<T>(a: &mut T, b: &mut T) { unsafe { let x = (a as *mut T).read(); (a as *mut T).write((b as *mut T).read()); (b as *mut T).write(x); } }
static mut S: Opt<D> = Opt::None;
static T: (D, i32) = (D(99), 5);
const K: [D; 2] = [D(60), D(61)];
fn set(s: &mut [D], i: usize, d: D) { s[i] = d; }
fn main() {
    { let _z = Z; w("| "); } w("\n");
    { let a = Z; let b = a; w("| "); let _c = z(b, Z); w("| "); } w("\n");
    { Z; w("| "); let _ = Z; w("| "); let _a = ZZ { a: Z, b: (), c: Z }; let _y = Y {}; w("| "); } w("\n");
    { let x = ZZ { a: Z, b: (), c: Z }; let _a = x.a; w("| "); } w("\n");
    { let a = [Z, Z, Z]; w("| "); let _b = a; w("| "); } w("\n");
    { let mut c = C::Green; c = C::Blue; w("| "); let _d = id(c); C::Red; w("| "); } w("\n");
    { let c = C::Green; let _n = match c { C::Red => 1, C::Green => { w("m "); 2 } _ => 3 }; w("| "); } w("\n");
    { let _a = Big::A; let _b = Big::B(1, D(2), 3); let _c = Big::C { x: [D(4), D(5)], y: Z }; let _e = Big::E(One::Only(D(6), Z)); let _f = Big::F(7); w("| "); } w("\n");
    { let b = Big::C { x: [D(4), D(5)], y: Z }; match b { Big::C { y, .. } => { let _y = y; w("a "); } Big::E(One::Only(d, _)) => { let _d = d; } _ => {} } w("| "); } w("\n");
    { let mut l = List::Nil; let mut i = 0; while i < 5 { l = List::Cons(i, Bx::new(l)); i += 1; } let mut n = 0; let mut p = &l; while let List::Cons(v, r) = p { n += *v; p = r.get(); } num(n); w(" "); } w("\n");
    { let _t = tree(4); w("| "); } w("\n");
    { let _m = Many { a: [[D(1), D(2)], [D(3), D(4)]], b: [Z, Z, Z], c: [], d: (D(5), (Z, D(6))), e: [(D(7), 0), (D(8), 0)] }; w("| "); } w("\n");
    { let (a, _b) = two(D(1), Z); w("| "); let _x = two(a, C::Red); w("| "); } w("\n");
    { let _a = some(D(1), true); let _b = some(D(2), false); let _c = some(Z, false); let _d = some(3, false); w("| "); } w("\n");
    { num(gen::<Z>()); w("| "); num(gen::<D>()); w("| "); } w("\n");
    { let r = &D(5); let (a, b) = copyable(r); num(a.0 + b.0); w("| "); } w("\n");
    { let (mut a, mut b) = (D(1), D(2)); swap(&mut a, &mut b); w("| "); let _k = K; let _j = &K[1]; w("| "); } w("\n");
    unsafe { S = Opt::Some(D(80)); w("| "); S = Opt::Some(D(81)); w("| "); S = Opt::None; num(T.0.0 + T.1); } w("\n");
    { let mut a = [D(1), D(2), D(3)]; set(&mut a, 1, D(4)); w("| "); a[2] = D(5); let p = &mut a[0]; *p = D(6); w("| "); a = [D(7), D(8), D(9)]; w("| "); } w("\n");
    { let b = Bx::new(D(10)); num(b.get().0); w(" "); let _d = b.take(); w("| "); } w("\n");
    { let b = Bx::new((Z, D(11), Bx::new(D(12)))); let _c = Bx::new(b); w("| "); } w("\n");
    { unsafe { let p = malloc(16) as *mut D; p.write(D(1)); p.write(D(2)); *p = D(3); w("| "); let x = p.read(); free(p as *mut u8); w("| "); let _y = x; } } w("\n");
}
