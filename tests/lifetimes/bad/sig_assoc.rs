struct S<'a>(&'a [u8]);
impl<'a> S<'a> { fn first<'b>(&'b self, o: &'b [u8]) -> Option<&'a u8> {
 o.iter().next() } }
fn main() {}
