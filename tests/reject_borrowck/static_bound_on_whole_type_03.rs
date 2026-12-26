// E0521
use std::any::Any; struct Access<'a>(&'a str); trait Of { fn any(&self) -> &dyn Any; } trait Reflect: Any { fn boxed(self: Box<Self>) -> Box<dyn Any>; } trait Nor { fn n(&self) -> &dyn Any; } fn need<'a>(x: &Access<'a>) where Access<'a>: Any {}
impl<'a> Of for Access<'a> where Access<'a>: Any { fn any(&self) -> &dyn Any { self } }
impl<'a> Reflect for Access<'a> where Access<'a>: Any + Send { fn boxed(self: Box<Self>) -> Box<dyn Any> { self } }
fn on<'a>(x: &Access<'a>) { need(x) } //~ ERROR
fn main() {}
