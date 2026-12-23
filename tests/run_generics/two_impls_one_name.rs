// Items of one name in two impls of a type: what the impls ask can rule out that both are for the same type.
trait C { type O; } impl C for i32 { type O = u32; }
trait I {} trait Num { fn n(&self) -> u64; } impl Num for u8 { fn n(&self) -> u64 { *self as u64 } } impl Num for u16 { fn n(&self) -> u64 { *self as u64 * 10 } }
#[derive(Clone)] struct W<A, B>(A, B);
impl<A: C<O = B>, B: I> W<A, B> { fn m(&self) -> u8 { 1 } }
impl W<i32, u32> { fn m(&self) -> u8 { 2 } }
struct Bx<T>(T);
impl<T: Num> Bx<T> { const N: u8 = 1; fn go(&self) -> u64 { self.0.n() } fn new(t: T) -> Self { Bx(t) } }
impl Bx<String> { const N: u8 = 2; fn go(&self) -> u64 { self.0.len() as u64 + 1000 } fn new(t: &str) -> Self { Bx(t.to_string()) } }
impl<T: Num> Bx<Vec<T>> { fn go(&self) -> u64 { self.0.iter().map(|x| x.n()).sum() } }
fn main() {
    println!("{}", W(1i32, 2u32).m());
    println!("{} {} {}", Bx(3u8).go(), Bx("ab".to_string()).go(), Bx(vec![1u16, 2]).go());
    println!("{} {}", Bx::<u16>::new(7).go(), Bx::<String>::new("abc").go());
    println!("{} {}", Bx::<u16>::N, Bx::<String>::N);
}
