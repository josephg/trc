use std::any::Any; struct Access<'a>(&'a str); trait Of { fn any(&self) -> &dyn Any; } trait Reflect: Any { fn boxed(self: Box<Self>) -> Box<dyn Any>; } trait Nor { fn n(&self) -> &dyn Any; } fn need<'a>(x: &Access<'a>) where Access<'a>: Any {}
impl<'a> Of for Access<'a> where Access<'a>: Any { fn any(&self) -> &dyn Any { self } }
impl<'a> Reflect for Access<'a> where Access<'a>: Any + Send { fn boxed(self: Box<Self>) -> Box<dyn Any> { self } }
fn cast<'r, 'a>(x: &'r Access<'a>) -> &'r dyn Any where Access<'a>: Any { x }
fn down<'r, 'a>(x: &'r dyn Any) -> Option<&'r Access<'a>> where Access<'a>: Any { x.downcast_ref() }
fn down2<'r, 'a>(x: &'r dyn Any) -> Option<&'r Access<'a>> { x.downcast_ref() }
fn onn<'a>(x: &Access<'a>) where Access<'a>: Any { need(x) }
fn str<'a>(x: &'a str) -> &'static str where &'a str: Any { x }
fn main() {}
