// Attributes in front of lifetimes in lists of parameters, whose names bodies use.
struct Two<'a, #[cfg(true)] 'b>(&'a u8, &'b u8);
impl<'a, #[cfg(true)] 'b> Two<'a, 'b> {
    fn second(&self) -> &'b u8 {
        let x: &'b u8 = self.1;
        x
    }
}
trait Pick<#[allow(unused)] 'a> {
    fn pick<'c, #[allow(unused)] 'b>(x: &'b u8, _: &'c u8) -> &'b u8 {
        let z: &'b u8 = x;
        z
    }
}
impl Pick<'_> for u8 {}
fn last<#[allow(unused)] 'a, #[allow(unused)] 'b>(_: &'a u8, y: &'b u8) -> &'b u8 {
    let z: &'b u8 = y;
    z
}
fn main() {
    let (a, b) = (1, 2);
    println!("{} {} {}", Two(&a, &b).second(), <u8 as Pick>::pick(&a, &b), last(&a, &b));
}
