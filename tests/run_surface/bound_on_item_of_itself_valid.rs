mod part1 {
pub struct Xp<'a>(&'a u8); trait Cx<'a, 'b> { type P; fn ve(&mut self, e: &'b u8) -> &'a u8; } struct Df<'a, 'b>(&'a u8, &'b u8); struct Pu<'a>(&'a u8); impl<'a, 'b> Cx<'a, 'b> for Df<'a, 'b> { type P = Df<'a, 'b>; fn ve(&mut self, e: &'b u8) -> &'a u8 { &1 } }
fn we<'a, 'b, V>(v: &mut V, e: &'b u8) -> &'a u8 where V: Cx<'a, 'b>, V::P: Cx<'a, 'b, P = V::P> { &1 } impl<'l, 'e> Cx<'l, 'e> for Pu<'_> { type P = Df<'l, 'e>; fn ve(&mut self, e: &'e u8) -> &'l u8 { we(self, e) } }
}
mod part2 {
pub struct Xp<'a>(&'a u8); trait Cx<'a, 'b> { type P; fn ve(&mut self, e: &'b u8) -> &'a u8; } struct Df<'a, 'b>(&'a u8, &'b u8); struct Pu<'a>(&'a u8); impl<'a, 'b> Cx<'a, 'b> for Df<'a, 'b> { type P = Df<'a, 'b>; fn ve(&mut self, e: &'b u8) -> &'a u8 { &1 } }
fn we<'a, 'b, V>(v: &mut V, e: &'b u8) -> &'a u8 where V: Cx<'a, 'b>, V::P: Cx<'a, 'b, P = V::P> { &1 } impl<'l, 'e, 'z> Cx<'l, 'e> for Pu<'z> { type P = Df<'l, 'e>; fn ve(&mut self, e: &'e u8) -> &'l u8 { we(self, e) } }
}
mod part3 {
pub struct Xp<'a>(&'a u8); trait Cx<'a, 'b> { type P; fn ve(&mut self, e: &'b u8) -> &'a u8; } struct Df<'a, 'b>(&'a u8, &'b u8); struct Pu<'a>(&'a u8); impl<'a, 'b> Cx<'a, 'b> for Df<'a, 'b> { type P = Df<'a, 'b>; fn ve(&mut self, e: &'b u8) -> &'a u8 { &1 } }
fn we<'a, 'b, V>(v: &mut V, e: &'b u8) -> &'a u8 where V: Cx<'a, 'b>, V::P: Cx<'a, 'b> { &1 } impl<'l, 'e, 'z> Cx<'l, 'e> for Pu<'z> { type P = Df<'l, 'e>; fn ve(&mut self, e: &'e u8) -> &'l u8 { we(self, e) } }
}
mod part4 {
pub struct Xp<'a>(&'a u8); trait Cx<'a, 'b> { type P; fn ve(&mut self, e: &'b u8) -> &'a u8; } struct Df<'a, 'b>(&'a u8, &'b u8); struct Pu<'a>(&'a u8); impl<'a, 'b> Cx<'a, 'b> for Df<'a, 'b> { type P = Df<'a, 'b>; fn ve(&mut self, e: &'b u8) -> &'a u8 { &1 } }
fn we<'a, 'b, V>(v: &mut V, e: &'b u8) -> &'a u8 where V: Cx<'a, 'b, P = Df<'a, 'b>> { &1 } impl<'l, 'e, 'z> Cx<'l, 'e> for Pu<'z> { type P = Df<'l, 'e>; fn ve(&mut self, e: &'e u8) -> &'l u8 { we(self, e) } }
}
mod part5 {
pub struct Xp<'a>(&'a u8); trait Cx<'a, 'b> { type P; fn ve(&mut self, e: &'b u8) -> &'a u8; } struct Df<'a, 'b>(&'a u8, &'b u8); struct Pu<'a>(&'a u8); impl<'a, 'b> Cx<'a, 'b> for Df<'a, 'b> { type P = Df<'a, 'b>; fn ve(&mut self, e: &'b u8) -> &'a u8 { &1 } }
fn we<'a, 'b, V>(v: &mut V, e: &'b u8) -> &'a u8 where V: Cx<'a, 'b>, V::P: Cx<'a, 'b, P = V::P> { &1 } struct Pv; impl<'l, 'e> Cx<'l, 'e> for Pv { type P = Df<'l, 'e>; fn ve(&mut self, e: &'e u8) -> &'l u8 { we(self, e) } }
}
fn main() {}
