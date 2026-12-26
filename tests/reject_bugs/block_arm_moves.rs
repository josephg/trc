// The value of a block is moved, also when a later arm is a `&T`: only a bare place is lent on.
struct T(u32);
struct L<'t> { ty: &'t mut T }
enum E<'t> { R(L<'t>), O }
struct Ctx<'t> { e: E<'t>, c: &'t mut T }
impl<'t> Ctx<'t> {
    fn reg(&mut self) -> u32 {
        let t = if let E::R(ref c) = self.e { c.ty } else { &*self.c }; //~ ERROR
        t.0
    }
}
fn main() {
    let (mut a, mut b) = (T(1), T(2));
    println!("{}", Ctx { e: E::R(L { ty: &mut a }), c: &mut b }.reg());
    println!("{}", Ctx { e: E::O, c: &mut b }.reg());
}
