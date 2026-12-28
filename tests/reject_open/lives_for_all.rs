// `Of<F, u16>` has the trait only for `'static`, and the impl of `Two` asks it for all lifetimes.
use std::marker::PhantomData;
struct Of<F, N>(PhantomData<(F, N)>);
trait Lives<'a> {}
impl<F> Lives<'static> for Of<F, u16> {}
trait Two<N> {
    fn two(&self) -> usize;
}
impl<F> Two<u16> for F
where
    F: for<'a> Fn(&'a str) -> &'a str,
    Of<F, u16>: for<'a> Lives<'a>,
{
    fn two(&self) -> usize {
        self("abc").len()
    }
}
fn whole(s: &str) -> &str {
    s
}
fn two<N, F: Two<N>>(f: F) -> usize {
    f.two()
}
fn main() {
    println!("{}", two::<u16, _>(whole)); //~ ERROR implementation of `Lives` is not general enough
}
