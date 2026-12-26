// lifetime
trait Any<'a>: 'a { fn n(&self) -> u32; } impl<'a> Any<'a> for &'a str { fn n(&self) -> u32 { 1 } } impl<'a> dyn Any<'a> { fn get(&self) -> u32 { self.n() } } fn take<'a>(x: &dyn Any<'a>) {} fn takeb<'a>(x: Box<dyn Any<'a>>) {}
fn h<'a>(x: &'a str) -> Box<dyn Any<'static>> { Box::new(x) } //~ ERROR
fn main() {}
