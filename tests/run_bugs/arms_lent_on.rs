// The first arm is a place of type `&mut T` behind a `&`, a later one a `&T`: the first is lent on then, not moved (naga).
struct T(u8);
struct L<'t> { ty: &'t mut T }
enum E<'t> { R(L<'t>), C(Option<L<'t>>), O }
struct Ctx<'t> { e: E<'t>, c: &'t mut T, m: &'t mut u8 }
impl<'t> Ctx<'t> {
    fn reg(&mut self) -> u8 {
        let t = match self.e { E::R(ref c) | E::C(Some(ref c)) => c.ty, E::C(None) | E::O => { &*self.c } };
        *self.m += 1;
        t.0
    }
    fn arr(&self) -> usize { let a = [self.c, &*self.c]; a.len() }
}
fn main() {
    let (mut a, mut b, mut m) = (T(1), T(2), 0);
    let mut c = Ctx { e: E::R(L { ty: &mut a }), c: &mut b, m: &mut m };
    println!("{} {}", c.reg(), c.arr());
    c.e = E::O;
    println!("{}", c.reg());
    c.e = E::C(None);
    println!("{} {}", c.reg(), c.m);
}
