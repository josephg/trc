use std::any::Any;
trait Up: 'static {} trait Up2: Up {}
trait A { fn a<F: Any>(&self, f: F); fn b<F: Up2>(&self, f: F); fn c<'a, F: 'a>(&self, f: F, x: &'a u8); fn d<T>(&self, f: &'static T); fn e<T>(&self) -> T where T: 'static; }
impl A for u8 { fn a<F: Any + 'static>(&self, f: F) {} fn b<F>(&self, f: F) where F: Up2 + 'static {} fn c<'a, F>(&self, f: F, x: &'a u8) where F: 'a {} fn d<T: 'static>(&self, f: &'static T) {} fn e<U: 'static>(&self) -> U { loop {} } }
trait B<'a> { fn f<F: 'a>(&self, f: F); } impl B<'static> for u8 { fn f<F: 'static>(&self, f: F) {} }
trait C { type G<'a, T> where T: 'a; type H<'a, 'b> where 'a: 'b; } impl C for u8 { type G<'a, T> = &'a T where T: 'a; type H<'x, 'y> = u8 where 'x: 'y; }
fn main() {}
