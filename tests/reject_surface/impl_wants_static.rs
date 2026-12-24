trait A { fn f<F>(&self, f: F); }
impl A for u8 { fn f<F>(&self, _: F) where F: Send + 'static {} } //~ ERROR
fn main() {}
