// Methods whose names a trait has too: which comes first depends on how each takes `self`.
trait Val { fn or(self, x: u32) -> u32; fn count(&self) -> u32; fn take(&mut self) -> u32; fn len(self) -> usize; }
#[derive(Clone, Copy)] struct A(u32);
impl A { fn or(&self, x: u32) -> u32 { self.0 + x } fn count(&self) -> u32 { 1 } fn take(&mut self) -> u32 { self.0 += 1; self.0 } fn hash(&self) -> u32 { 7 } }
impl Val for A { fn or(self, x: u32) -> u32 { 100 + x } fn count(&self) -> u32 { 200 } fn take(&mut self) -> u32 { 300 } fn len(self) -> usize { 400 } }
#[derive(Clone, Copy)] struct B(u32);
impl B { fn or(self, x: u32) -> u32 { self.0 + x } fn count(&mut self) -> u32 { self.0 += 1; 2 } fn take(self) -> u32 { 3 } }
impl Val for B { fn or(self, x: u32) -> u32 { 500 + x } fn count(&self) -> u32 { 600 } fn take(&mut self) -> u32 { 700 } fn len(self) -> usize { 800 } }
// Only for the reference: found where the value itself has nothing.
struct C(u32);
impl C { fn or(&mut self, x: u32) -> u32 { self.0 + x } fn hash(self) -> u32 { self.0 } }
impl Val for &C { fn or(self, x: u32) -> u32 { 900 + x } fn count(&self) -> u32 { 901 } fn take(&mut self) -> u32 { 902 } fn len(self) -> usize { 903 } }
struct G<T>(T);
impl G<u8> { fn count(&self) -> u32 { 8 } }
impl G<u16> { fn count(&self) -> u32 { 16 } }
impl<T: Copy> G<T> { fn or(&self, _: u32) -> T { self.0 } }
impl Val for [u8; 3] { fn or(self, x: u32) -> u32 { x } fn count(&self) -> u32 { 0 } fn take(&mut self) -> u32 { 0 } fn len(self) -> usize { 1000 } }
fn main() {
    let (mut a, mut b, mut c) = (A(1), B(1), C(1));
    println!("{} {} {} {} {}", a.or(5), a.count(), a.take(), a.hash(), a.len());
    println!("{} {} {}", (&a).or(5), (&a).count(), (&mut a).take());
    println!("{} {} {} {}", b.or(5), b.count(), b.take(), b.len());
    println!("{} {} {}", (&b).or(5), (&mut b).count(), (&mut b).take());
    println!("{} {} {}", c.or(5), (&c).or(5), (&mut c).or(5));
    println!("{} {} {}", (&c).count(), c.len(), c.hash());
    println!("{} {} {} {}", G(1u8).count(), G(1u16).count(), G(3u64).or(1), (&G('x')).or(1));
    println!("{} {} {}", [1u8, 2, 3].len(), [1u8, 2].len(), (&[1u16, 2, 3, 4]).len());
}
