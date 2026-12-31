// Moved out after somebody had a `&mut` to it: rustc forgets that at the end of a basic block, and what is made of parts without destructors has none.
#[derive(Debug)]
pub enum V<'a> { U8(u8), S(String), B(&'a [V<'a>]), M(M), O(Option<Box<u8>>) }
#[derive(Clone, Copy, Debug)] pub struct M(u8); impl M { const fn d() -> M { M(1) } }
const fn many() -> [V<'static>; 4] {
    let mut l = [const { V::U8(0) }; 4];
    let mut i = 0;
    while i < l.len() { std::mem::forget(std::mem::replace(&mut l[i], V::U8(i as u8))); i += 1 }
    l
}
static L: [V<'static>; 4] = many();
const fn touch(v: &mut V) -> u8 { if let V::U8(n) = v { *n += 1 } 1 }
const fn called() -> V<'static> { let mut l = V::U8(0); touch(&mut l); let m = l; m }
const fn by_match(mut l: V<'static>) -> V<'static> { match &mut l { V::U8(n) => *n = 8, _ => {} } l }
const fn by_loop() -> V<'static> { let mut l = V::U8(3); let mut i = 0; while i < 2 { let r = &mut l; touch(r); i += 1 } l }
const D: V<'_> = V::B(&[V::U8(1), V::B(&[V::M(M::d())]), V::O(None)]);
const E: &[V<'_>] = &[V::U8(1), V::S(String::new())];
const F: &[V<'_>] = { const G: V<'_> = V::B(&[V::M(M::d()), V::U8(1), V::M(M::d()), V::U8(2), V::M(M::d())]); &[G] };
fn main() { println!("{:?} {:?} {:?} {:?} {:?} {} {:?}", L, called(), by_match(V::U8(1)), by_loop(), D, E.len(), F); }
