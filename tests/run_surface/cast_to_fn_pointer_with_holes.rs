// `f as fn(_, _) -> _` is told by `f` at once.
#[derive(Clone, Copy)] pub struct P<'a>(&'a str); #[derive(Debug)] pub enum W<'a> { C(&'a str, u8), M(&'a str, u8) } type R<T> = Result<T, String>;
fn comp<'a>(s: u8, p: P<'a>) -> R<W<'a>> { Ok(W::C(p.0, s)) } fn module<'a>(s: u8, p: P<'a>) -> R<W<'a>> { Ok(W::M(p.0, s)) }
fn parse<'a>(p: P<'a>, c: bool) -> R<W<'a>> { let (span, ctor) = if c { (1u8, comp as fn(_, _) -> _) } else { (2u8, module as fn(_, _) -> _) }; let _ = p; Ok(ctor(span, p)?) }
fn main() { println!("{:?} {:?}", parse(P("x"), true), parse(P("y"), false)); }
