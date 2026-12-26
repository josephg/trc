// `for<'a> Fn(&'a T) -> &'a U` is a bound on a trait and one on what its associated type is. The second was looked up in the table of traits:
// found by tests/asserts.sh, as a crash only now and then.
use std::marker::PhantomData;
struct Of<F, N>(PhantomData<(F, N)>);
trait Lives<'a> {}
impl<F> Lives<'static> for Of<F, u16> {}
impl<'a, F> Lives<'a> for Of<F, u8> {}

trait Two<N> { fn two(&self) -> usize; }
impl<F> Two<u8> for F where F: for<'a> Fn(&'a str) -> &'a str, Of<F, u8>: for<'a> Lives<'a> { fn two(&self) -> usize { self("abc").len() } }
impl<F> Two<u16> for F where F: for<'a> Fn(&'a str) -> &'a str, Of<F, u16>: for<'a> Lives<'a> { fn two(&self) -> usize { 0 } }
fn whole(s: &str) -> &str { s }
fn two<N, F: Two<N>>(f: F) -> usize { f.two() }

fn main() {
    println!("{}", two(whole));
}
