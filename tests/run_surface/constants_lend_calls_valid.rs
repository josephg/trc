// In a constant the value of a call lasts for ever when it is lent, as rustc makes it a constant of its own (the crate `time`).
pub enum In<'a> { Lit(&'a str), Y(Yr), M(Mo), Comp(&'a [In<'a>]) }
#[derive(Clone, Copy)] pub struct Yr { p: Pad } #[derive(Clone, Copy)] pub enum Pad { Z, S } impl Yr { pub const fn default() -> Self { Yr { p: Pad::Z } } pub const fn with(self, p: Pad) -> Self { Yr { p } } }
#[derive(Clone, Copy)] pub struct Mo; impl Mo { pub const fn default() -> Self { Mo } }
pub struct V3<'a> { i: In<'a>, max: usize }
impl<'a> In<'a> { pub const fn into(self) -> V3<'a> { let max = 3; V3 { i: self, max } } }
const D: V3<'_> = In::Comp(&[In::Y(Yr::default()), In::Lit("-"), In::M(Mo::default()), In::Y(Yr::default().with(Pad::S))]).into();
const E: V3<'_> = In::Comp(&[In::Comp(&[In::Y(Yr::default())]), In::Lit("-")]).into();
fn n(i: &In) -> usize { match i { In::Comp(l) => l.iter().map(n).sum(), In::Lit(s) => s.len(), _ => 10 } }
fn main() { println!("{} {} {}", n(&D.i), n(&E.i), D.max); }
