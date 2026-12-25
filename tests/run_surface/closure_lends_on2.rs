//! A `let` with a type and an assignment lend a reference on: a closure then captures what it points to, not the variable.
trait Say { fn say(&self) -> u64; fn poke(&mut self, _n: u64) {} }
impl Say for u8 { fn say(&self) -> u64 { *self as u64 } fn poke(&mut self, n: u64) { *self += n as u8 } }
struct S<T>(T, u64);
impl<T> Say for S<T> { fn say(&self) -> u64 { self.1 } }
struct Two<'a> { r: &'a u32, m: &'a mut u32 }
fn help(x: &dyn Say) -> u64 { x.say() }
#[inline(never)]
fn dirt(n: usize) -> usize { let a = [n; 300]; a.iter().map(|x| std::hint::black_box(*x)).sum() }

fn thin<'a>(pa: &'a u8) -> impl Fn() -> u64 + use<'a> { || { let x: &u8; x = pa; x.say() } }
fn typed<'a>(pa: &'a S<u32>) -> impl Fn() -> u64 + use<'a> { || { let x: &S<u32> = pa; x.say() } }
fn nested<'a>(s: &'a str) -> impl Fn() -> usize + use<'a> { || { let g = || { let t: &str = s; t.len() }; g() } }
fn array<'a>(la: &'a [u32; 3]) -> impl Fn(u32) -> u32 + use<'a> { |k| { if k > 1 { let x: &[u32; 3] = la; return x[1]; } k } }
fn field<'a>(t: Two<'a>) -> impl Fn() -> u32 + use<'a> { let r = (t.r, 1); || { let x: &u32; x = r.0; *x } }
fn shared<'a>(pa: &'a mut dyn Say) -> impl Iterator<Item = u64> + use<'a> { (0..3).map(|k| { let x: &dyn Say = pa; help(x) + k }) }
fn changed<'a, T: Say>(pa: &'a mut T) -> impl FnMut(u64) -> u64 + use<'a, T> { |k| { let x: &mut T = pa; x.poke(k); x.say() } }
fn assigned<'a>(pa: &'a mut [u32]) -> impl FnMut(u32) -> u32 + use<'a> { |k| { let x: &mut [u32]; x = pa; x[0] += k; x[0] } }

fn main() {
    let (s, mut a, mut b, mut c, mut d) = (S(1u32, 77), 7u8, 8u8, [5, 6], 4);
    let (f, g, h, i) = (thin(&9), typed(&s), nested("abcde"), array(&[1, 2, 3]));
    let (j, k, mut l, mut m) = (field(Two { r: &3, m: &mut d }), shared(&mut a), changed(&mut b), assigned(&mut c));
    dirt(5);
    println!("{} {} {} {} {} {}", f(), g(), h(), i(0), i(2), j());
    println!("{:?} {} {} {} {}", k.collect::<Vec<_>>(), l(1), l(2), m(1), m(2));
}
