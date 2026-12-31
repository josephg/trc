// The trait's own bounds tell the item, and the object says another type.
trait Bar { type Out; }
trait Foo: Bar<Out = u8> {}
struct S;
impl Bar for S { type Out = u8; }
impl Foo for S {}
fn main() {
    let _x: &dyn Foo<Out = u32> = &S; //~ ERROR
}
