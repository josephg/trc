trait Tr {}
struct Two<'a, 'b, T: ?Sized + 'a + 'b>(&'a T, &'b T);
fn f<'x>(_: Two<'x, 'x, dyn Tr>, _: &'x u8) {}
fn main() {}
