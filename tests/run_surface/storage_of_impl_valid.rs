use std::fmt::Debug;
struct So<T>(T);
trait Ca<Id: ?Sized> { type St: AsRef<str>; fn fe(&mut self, id: &Id) -> Result<&So<Self::St>, impl Debug>; fn di<'a>(&self, id: &'a Id) -> Option<impl Debug + 'a>; }
fn a() {} impl<'b, C: Ca<Id>, Id: ?Sized> Ca<Id> for &'b mut C { type St = C::St; fn fe(&mut self, id: &Id) -> Result<&So<Self::St>, impl Debug> { C::fe(self, id) } fn di<'a>(&self, id: &'a Id) -> Option<impl Debug + 'a> { C::di(self, id) } }
fn b() {} impl<C: Ca<Id>, Id: ?Sized> Ca<Id> for Box<C> { type St = C::St; fn fe(&mut self, id: &Id) -> Result<&So<Self::St>, impl Debug> { C::fe(self, id) } fn di<'a>(&self, id: &'a Id) -> Option<impl Debug + 'a> { C::di(self, id) } }
fn main() {}
