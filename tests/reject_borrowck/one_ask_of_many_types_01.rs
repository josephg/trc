// E0425
#[derive(Clone, PartialEq, PartialOrd, Debug)] pub struct Na(u64); macro_rules! im { ($($u:ident)*) => { $( impl<'a> TryFrom<&'a Na> for $u { type Error = (); fn try_from(v: &'a Na) -> Result<$u, ()> { Ok(v.0 as $u) } } impl From<$u> for Na { fn from(v: $u) -> Na { Na(v as u64) } } impl<'a> Wf<&'a Na> for $u { fn wf(v: &'a Na) -> $u { v.0 as $u } } impl Pu for $u {} )* } } pub trait Wf<T> { fn wf(v: T) -> Self; } im!(u8 u64); pub trait Pu: Copy + 'static + for<'a> Wf<&'a Na> + for<'a> TryFrom<&'a Na> {}
fn a<I: Iterator<Item = Na>>(b: &Na, d: I) -> Option<Na> { match b { Na(b) if *b < 9 => al::<_, u64>(d, *b), _ => None } } //~ ERROR
fn main() {}
