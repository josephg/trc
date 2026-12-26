struct Bo<'a>(&'a str);
trait Pt<'i, const V: u8, const O: bool> { type Il; type Out; fn li(v: &'i str) -> Self::Il; fn pa(s: &'i str) -> Result<Self::Out, u8>; }
type Po<'i, const V: u8, const O: bool> = <() as Pt<'i, V, O>>::Out;
type Pi<'i, const V: u8, const O: bool> = <() as Pt<'i, V, O>>::Il;
struct Lx<'i>(&'i str);
impl<'i> Lx<'i> { pub fn it<const V: u8, const O: bool>(&mut self) -> Result<Pi<'i, V, O>, u8> where (): Pt<'i, V, O> { Ok(<() as Pt<'i, V, O>>::li(self.0)) } }
impl<'i> Pt<'i, 1, false> for () { type Il = Bo<'i>; type Out = Vec<Bo<'i>>; fn li(v: &'i str) -> Self::Il { Bo(v) } fn pa(s: &'i str) -> Result<Self::Out, u8> { let mut l = Lx(s); let mut v = Vec::new(); v.push(l.it::<1, false>()?); Ok(v) } }
impl<'i> Pt<'i, 1, true> for () { type Il = Bo<'i>; type Out = Vec<Bo<'static>>; fn li(v: &'i str) -> Self::Il { Bo(v) } fn pa(s: &'i str) -> Result<Self::Out, u8> { Ok(vec![]) } }
pub fn pg<'i, const V: u8, const O: bool>(s: &'i str) -> Result<Po<'i, V, O>, u8> where (): Pt<'i, V, O> { <() as Pt<'i, V, O>>::pa(s) }
struct Fa<T: Ha>(T::It); trait Ha { type It; } struct Hb<'a>(&'a u8); impl<'a> Ha for &'a u8 { type It = Hb<'a>; } struct Fb<'a>(Fa<&'a u8>, u8);
fn a(s: &str) -> Result<Vec<Bo<'_>>, u8> { Ok(pg::<1, false>(s)?) }
fn b(s: &str) -> Result<Vec<Bo<'static>>, u8> { Ok(pg::<1, true>(s)?) }
fn d<'i>(l: &mut Lx<'i>) -> Result<Bo<'i>, u8> { l.it::<1, false>() }
fn main() {}
