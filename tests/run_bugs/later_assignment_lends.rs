// flags: --edition 2021
// `let x;` has its type from the first assignment: a later one of a `&mut` lends it on and does not move it (naga).
struct T(u8);
impl T { fn grow(&mut self) -> &mut Self { self.0 += 1; self } }
enum K<'t> { A(&'t mut T), B(Option<&'t mut T>), C }
struct Cx<'w, 't> { k: K<'t>, ct: &'t mut T, w: &'w u8 }
impl<'w, 't> Cx<'w, 't> {
    fn a(&mut self) -> u8 {
        let e; let ty;
        match self.k {
            K::A(ref mut c) | K::B(Some(ref mut c)) => { e = 1; ty = &mut **c; }
            K::B(None) | K::C => { e = 2; ty = self.ct; }
        };
        ty.grow(); e + ty.0
    }
    fn b(&mut self) -> u8 { let ty: &mut T; ty = self.ct; ty.grow(); ty.0 }
    fn c(&mut self) -> u8 { let mut ty = &mut T(4); if self.w == &0 { ty = self.ct; } ty.grow(); ty.0 }
    fn d(&mut self) -> u8 {
        let ty = match self.k { K::A(ref mut c) => &mut **c, _ => self.ct };
        ty.grow(); ty.0
    }
}
fn main() { let (mut x, mut y) = (T(1), T(2)); let mut c = Cx { k: K::A(&mut x), ct: &mut y, w: &0 }; println!("{} {} {} {}", c.a(), c.b(), c.c(), c.d()); c.k = K::C; println!("{} {}", c.a(), c.d()); c.k = K::B(None); c.a(); }
