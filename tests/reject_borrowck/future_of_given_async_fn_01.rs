// lifetime
use std::{pin::Pin, future::Future, cell::RefCell}; struct Cx(u8); type Fut<'a> = Pin<Box<dyn Future<Output = u8> + 'a>>; struct Job { f: Box<dyn for<'a> FnOnce(&'a RefCell<&mut Cx>) -> Fut<'a>> } struct J2 { f: Box<dyn for<'a> FnOnce(&'a RefCell<Cx>) -> Fut<'a>> } struct J3 { f: Box<dyn for<'a> FnOnce(&'a RefCell<&mut Cx>) -> Pin<Box<dyn Future<Output = u8> + 'a>>> } struct J4 { f: Box<dyn for<'a, 'b> FnOnce(&'a RefCell<&'b Cx>) -> Fut<'a>> } async fn rd(x: &RefCell<&mut Cx>) -> u8 { x.borrow().0 }
fn g<'x>(o: &'x u8) -> Job { Job { f: Box::new(move |ctx| Box::pin(async move { *o })) } } //~ ERROR
fn main() {}
