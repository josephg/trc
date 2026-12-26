trait Any<'a>: 'a { fn n(&self) -> u32; } impl<'a> Any<'a> for &'a str { fn n(&self) -> u32 { 1 } } impl<'a> dyn Any<'a> { fn get(&self) -> u32 { self.n() } } fn take<'a>(x: &dyn Any<'a>) {} fn takeb<'a>(x: Box<dyn Any<'a>>) {}
fn a<'a>(x: &'a &'a str) -> u32 { <dyn Any>::get(x) }
fn b<'a>(x: &'a &'a str) -> u32 { <dyn Any<'a>>::get(x) }
fn c<'a>(x: &'a &'a str) -> u32 { let y: &dyn Any<'a> = x; y.get() }
fn d<'a>(x: &'a &'a str) { take(x) }
fn f<'a>(x: &'a str) { let y: Box<dyn Any<'a>> = Box::new(x); y.get(); }
fn i<'a>(x: &'a str) -> Box<dyn Any<'a> + 'a> { Box::new(x) }
fn j<'a: 'a>(x: &'a str) -> Box<dyn Any<'a>> { Box::new(x) }
fn k<'a>(x: &'a str) { let y: Box<dyn Any<'_>> = Box::new(x); y.get(); }
fn l<'a>(x: &'a dyn Any<'a>) -> u32 { x.get() }
fn main() {}
