trait Store {} impl Store for u8 {}
pub struct Split<'a, T, P> where T: 'a + Store, P: FnMut(usize, &bool) -> bool { s: &'a [T], p: P }
impl<'a, T, P> Clone for Split<'a, T, P> where T: 'a + Store, P: FnMut(usize, &bool) -> bool + Clone { fn clone(&self) -> Self { Split { s: self.s, p: self.p.clone() } } }
#[derive(Clone)] pub struct SplitN<'a, T, P> where T: 'a + Store, P: FnMut(usize, &bool) -> bool { inner: Split<'a, T, P>, count: usize }
fn main() { let s = SplitN { inner: Split { s: &[1u8], p: |_, b: &bool| *b }, count: 3 }; println!("{}", s.clone().count + s.inner.s.len()); }
