trait Get<'a> { type Out; }
fn call<F, T: for<'b> Get<'b>>(_: F) where F: for<'a> Fn(<T as Get<'a>>::Out) -> &'a u8 {} //~ ERROR binding for associated type `Output` references lifetime `'a`
fn main() {}
