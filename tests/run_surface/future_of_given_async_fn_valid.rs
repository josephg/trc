use std::{pin::Pin, future::Future, cell::RefCell}; struct Cx(u8); type Fut<'a> = Pin<Box<dyn Future<Output = u8> + 'a>>; struct Job { f: Box<dyn for<'a> FnOnce(&'a RefCell<&mut Cx>) -> Fut<'a>> } struct J2 { f: Box<dyn for<'a> FnOnce(&'a RefCell<Cx>) -> Fut<'a>> } struct J3 { f: Box<dyn for<'a> FnOnce(&'a RefCell<&mut Cx>) -> Pin<Box<dyn Future<Output = u8> + 'a>>> } struct J4 { f: Box<dyn for<'a, 'b> FnOnce(&'a RefCell<&'b Cx>) -> Fut<'a>> } async fn rd(x: &RefCell<&mut Cx>) -> u8 { x.borrow().0 }
fn a<F>(f: F) -> Job where F: AsyncFnOnce(&RefCell<&mut Cx>) -> u8 + 'static { Job { f: Box::new(move |ctx| Box::pin(async move { f(ctx).await })) } }
fn b<F>(f: F) -> J2 where F: AsyncFnOnce(&RefCell<Cx>) -> u8 + 'static { J2 { f: Box::new(move |ctx| Box::pin(async move { f(ctx).await })) } }
fn c() -> Job { Job { f: Box::new(move |ctx| Box::pin(async move { rd(ctx).await })) } }
fn d() -> Job { Job { f: Box::new(|ctx| Box::pin(async move { ctx.borrow().0 })) } }
fn e() -> Job { Job { f: Box::new(|ctx| Box::pin(async { 1 })) } }
fn f<F>(f: F) -> J3 where F: AsyncFnOnce(&RefCell<&mut Cx>) -> u8 + 'static { J3 { f: Box::new(move |ctx| Box::pin(async move { f(ctx).await })) } }
fn h() -> J4 { J4 { f: Box::new(move |ctx| Box::pin(async move { ctx.borrow().0 })) } }
fn main() {}
