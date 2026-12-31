fn f<'a>(x: fn(&'a u8) -> &u8) -> fn(&'a u8) -> &'a u8 { x }
fn g<'a>(x: for<'b> fn(&'a u8, &'b u8) -> &'b u8) -> for<'b> fn(&'a u8, &'b u8) -> &'b u8 { x }
fn h<'a>(x: fn(&'a u8) -> for<'c> fn(&'c u8, &'a u8) -> &'c u8) {}
struct K<'a>(fn(&'a u8) -> &u8);
fn k<'a>(x: K<'a>) -> fn(&'a u8) -> &'a u8 { x.0 }
impl<'a> K<'a> { fn m(&self, f: fn(&'a u8) -> &u8) -> fn(&'a u8) -> &'a u8 { f } }
type T<'a> = fn(&'a str) -> Option<&str>;
fn t<'a>(x: T<'a>) -> fn(&'a str) -> Option<&'a str> { x }
fn b<'a>(y: &'a u8) { let z: fn(&'a u8) -> &u8 = |v| v; let w: fn(&'a u8) -> &'a u8 = z; w(y); }
