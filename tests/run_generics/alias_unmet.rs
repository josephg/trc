// An alias of an associated type that is not there is wrong only where it is used.
trait Same<R = Self> { type Output; const N: u32; }
impl<T> Same<T> for T { type Output = T; const N: u32 = 7; }
struct A;
#[derive(Debug)]
struct B(u8);
type Undefined = <A as Same<B>>::Output;
type Deep = Vec<Option<Undefined>>;
type Fine = Vec<<B as Same>::Output>;
fn f(x: Fine) -> usize { x.len() }
fn main() {
    type Inner = <A as Iterator>::Item;
    println!("{} {:?} {}", f(vec![B(1)]), Fine::from([B(2)]), <A as Same>::N);
}
