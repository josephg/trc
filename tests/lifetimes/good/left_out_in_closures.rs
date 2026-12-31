// Lifetimes that the parameters of a closure leave out: one for all that an alias makes of it, and those of objects are found out.
#![allow(warnings)]
mod closures {
    use std::borrow::Cow; pub struct A<'a>(&'a [u8]); pub trait Lx { type Bytes; type Str; type E; fn fold<T>(&mut self, t: T, on: impl Fn(&mut Self::Bytes, &mut T) -> Result<(), String>) -> Result<T, String>; }
    impl<'a> Lx for A<'a> { type Bytes = &'a [u8]; type Str = Cow<'a, str>; type E = (); fn fold<T>(&mut self, t: T, on: impl Fn(&mut Self::Bytes, &mut T) -> Result<(), String>) -> Result<T, String> { Ok(t) } }
    pub trait La: Lx { fn s(&mut self) -> Result<Self::Str, String>; } impl<'a> La for A<'a> { fn s(&mut self) -> Result<Self::Str, String> { let on = |b: &mut Self::Bytes, out: &mut Self::Str| { match std::str::from_utf8(b).map_err(|e| e.to_string())? { "" => (), s if out.is_empty() => *out = Cow::Borrowed(s), s => out.to_mut().push_str(s) }; Ok::<_, String>(()) }; self.fold(Cow::Borrowed(""), on) } }
    pub struct N<'a> { c: std::cell::Cell<Option<&'a N<'a>>>, v: u32 } type Node<'a> = &'a N<'a>; impl<'a> N<'a> { pub fn desc(&'a self) -> D<'a> { D(Some(self)) } } pub struct D<'a>(Option<&'a N<'a>>); impl<'a> Iterator for D<'a> { type Item = Node<'a>; fn next(&mut self) -> Option<Node<'a>> { None } }
    pub fn links(r: Node<'_>) -> usize { let l = |root: Node<'_>| root.desc().filter(|n| n.v == 1).count(); l(r) }
    pub fn is_null(a: &dyn std::fmt::Debug) -> Result<Vec<bool>, String> { Ok(vec![]) } pub fn arr() { let c = |a: std::sync::Arc<dyn std::fmt::Debug>| { let is_null = is_null(&a).unwrap(); assert_eq!(is_null, vec![true]); let f = format!("{:?}", &[a]); let f = f.split('\n').collect::<Vec<_>>(); assert_eq!(f, vec![""]); }; c(std::sync::Arc::new(1)); }
}
mod n1 {
    type Twice<'s> = (&'s str, &'s str);
    fn main() {
        let ok = |x: Twice<'_>| -> usize { let mut y = x.0; y = x.1; y.len() };
        ok(("a", "b"));
        let one = |x: Twice<'_>, z: &mut Vec<u8>| { let mut same: Twice<'_> = x; std::mem::swap(&mut same.0, &mut same.1); };
        one(("a", "b"), &mut vec![]);
        take(|x: Twice<'_>| join(x.0, x.1));
        let c = |x: Twice<'_>| join(x.0, x.1);
        c(("a", "b"));
    }
    fn take(f: impl Fn(Twice<'_>)) {}
    fn join<'a>(a: &'a str, b: &'a str) where { same(std::cell::Cell::new(a), std::cell::Cell::new(b)) }
    fn same<'a>(a: std::cell::Cell<&'a str>, b: std::cell::Cell<&'a str>) {}
    type Cells<'s> = (std::cell::Cell<&'s str>, std::cell::Cell<&'s str>);
    pub fn more() { let c = |x: Cells<'_>| same(x.0, x.1); }
}
mod objs {
    use std::sync::Arc; use std::any::Any;
    pub trait Seal<'a> {} pub trait Al<'a>: Seal<'a> + 'a { fn id(&self) -> u32; } impl<'a> dyn Al<'a> { pub fn down<T: Al<'a>>(&self) -> Option<&T> { None } }
    pub struct V<'a>(&'a str); impl<'a> Seal<'a> for V<'a> {} impl<'a> Al<'a> for V<'a> { fn id(&self) -> u32 { 1 } }
    pub fn a<'p, 'a>(x: &'p dyn Al<'a>) -> Option<&'p V<'a>> { x.down() }
    pub fn a2<'a>(x: &'a V<'a>) -> Option<&'a V<'a>> { <dyn Al>::down(x) }
    pub trait Arr: Any + std::fmt::Debug {} #[derive(Debug)] pub struct S; impl Arr for S {} impl Arr for Arc<dyn Arr> {}
    fn is_null(a: &dyn Arr) -> Result<Vec<bool>, ()> { Ok(vec![]) }
    pub fn b(v: Vec<Arc<dyn Arr>>) { let c = |a: Arc<dyn Arr>| { let n = is_null(&a).unwrap(); assert_eq!(n, vec![true]); }; for x in v { c(x) } }
    pub fn c() { let c = |a: Arc<dyn Arr>| { is_null(&a) }; let s: Arc<dyn Arr> = Arc::new(S); c(s).ok(); }
    pub fn d(v: Vec<Arc<dyn Arr>>) { let c = |a: &Arc<dyn Arr>| { let n = is_null(a.as_ref()).unwrap(); }; for x in &v { c(x) } }
    mod m { use super::*; pub type Ar = Arc<dyn Arr>; pub fn e(v: Vec<Ar>) { use super::is_null; let c = |array: Arc<dyn Arr>| { let is_null = is_null(&array).unwrap(); let f = format!("{:?}", &[array]); }; for x in v { c(x) } } }
}
mod objs2 {
    use std::error::Error; use std::sync::Arc; pub struct E(Vec<E>, Box<dyn Error + Send + Sync>); impl std::fmt::Debug for E { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) } } impl std::fmt::Display for E { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) } }
    impl Error for E { fn source(&self) -> Option<&(dyn Error + 'static)> { match self.0.len() { 0 => Some(self.1.as_ref()), _ => self.0.first().map(|e| e as &dyn Error) } } }
    pub fn a(x: &E) -> &(dyn Error + 'static) { let y: &dyn Error = x; y }
    pub trait T { fn t(&self) {} } impl T for u8 {} fn st(x: &(dyn T + 'static)) {}
    pub fn b(x: &u8) { let c = |t: &dyn T| t.t(); c(x); st(x as &dyn T); let v: Vec<&dyn T> = vec![x]; st(v[0]); let b: Box<dyn T> = Box::new(1u8); st(&*b); }
}
mod gluon {
    use std::fmt::Debug; use std::ops::Deref;
    pub struct Arena<'a, A> { v: std::cell::RefCell<Vec<Doc<'a, A>>> } pub enum Doc<'a, A> { Nil, T(&'a str), D(&'a Doc<'a, A>, A) }
    pub trait Alloc<'a, A: 'a> { type D: Deref<Target = Doc<'a, A>> + Clone; fn nil(&'a self) -> B<'a, Self, A> where Self: Sized; fn text(&'a self, t: &'a str) -> B<'a, Self, A> where Self: Sized; fn concat<I>(&'a self, i: I) -> B<'a, Self, A> where Self: Sized, I: IntoIterator, I::Item: Into<Doc<'a, A>> { loop {} } }
    pub struct B<'a, D: ?Sized, A: 'a>(pub &'a D, pub D::D) where D: Alloc<'a, A>; impl<'a, D: Alloc<'a, A>, A> B<'a, D, A> { pub fn append<E>(self, e: E) -> B<'a, D, A> where E: Into<Doc<'a, A>> { loop {} } pub fn group(self) -> Self { self } }
    impl<'a, A> Alloc<'a, A> for Arena<'a, A> { type D = &'a Doc<'a, A>; fn nil(&'a self) -> B<'a, Self, A> { loop {} } fn text(&'a self, t: &'a str) -> B<'a, Self, A> { loop {} } }
    impl<'a, D: Alloc<'a, A>, A> From<B<'a, D, A>> for Doc<'a, A> { fn from(b: B<'a, D, A>) -> Self { loop {} } } impl<'a, A> From<&'a str> for Doc<'a, A> { fn from(b: &'a str) -> Self { loop {} } }
    macro_rules! chain { ($a:expr, $f:expr $(, $r:expr)* $(,)?) => {{ let mut doc: B<'_, _, _> = $a.nil(); doc = doc.append($f); $( doc = doc.append($r); )* doc }} }
    pub struct Vb<I> { name: I, args: Vec<I>, typ: Option<String>, attrs: Vec<String> } pub fn doc<'a, A>(a: &'a Arena<'a, A>, s: Option<&'a str>) -> B<'a, Arena<'a, A>, A> { loop {} }
    pub struct P<'a, I: 'a, A: 'a> { arena: &'a Arena<'a, A>, i: &'a I } impl<'a, I: AsRef<str> + Debug + 'a, A: Debug + 'a> P<'a, I, A> {
      fn hang(&self, d: B<'a, Arena<'a, A>, A>, s: (B<'a, Arena<'a, A>, A>, bool), e: &'a I) -> B<'a, Arena<'a, A>, A> where A: Clone { loop {} }
      fn attrs<J: IntoIterator<Item = &'a String>>(&self, j: J) -> B<'a, Arena<'a, A>, A> { loop {} } fn meta(s: &'a Vb<I>) -> Option<&'a str> { None }
      pub fn e1(&self, binds: &'a [Vb<I>]) -> B<'a, Arena<'a, A>, A> where A: Clone { let arena = self.arena;
        let binding = |bind: &'a Vb<I>| { chain![arena, "let ", self.hang(arena.nil(), (arena.nil(), true), &bind.name).group()] };
        chain![arena, arena.concat(binds.iter().map(|b| binding(b)))] }
      pub fn e2(&self, binds: &'a [Vb<I>]) -> B<'a, Arena<'a, A>, A> where A: Clone { let arena = self.arena;
        let binding = |bind: &'a Vb<I>| { chain![arena, doc(arena, Self::meta(bind)), "x"] };
        chain![arena, arena.concat(binds.iter().map(|b| binding(b)))] }
      pub fn e3(&self, binds: &'a [Vb<I>]) -> B<'a, Arena<'a, A>, A> where A: Clone { let arena = self.arena;
        let binding = |bind: &'a Vb<I>| { chain![arena, self.attrs(&bind.attrs), if bind.args.is_empty() { arena.nil() } else { arena.text("x") }] };
        chain![arena, arena.concat(binds.iter().map(|b| binding(b)))] }
      pub fn e4(&self, binds: &'a [Vb<I>]) -> B<'a, Arena<'a, A>, A> where A: Clone { let arena = self.arena;
        let binding = |bind: &'a Vb<I>| { let decl = chain![arena, "let ", chain![arena, arena.concat(bind.args.iter().map(|a| { chain![arena, if a.as_ref() == "" { arena.text("?") } else { arena.nil() }, arena.text(a.as_ref() as &str).append(" ")] }))].group(), match bind.typ { None => arena.nil(), Some(ref t) => { arena.text(": ").append(&t[..]) } }, "="].group(); decl };
        chain![arena, arena.concat(binds.iter().map(|b| binding(b)))] }
    }
}
mod lower {
    use std::cell::Cell; pub struct Vb<'t, I>(&'t str, I); pub struct Ar<'a>(Cell<Vec<&'a str>>); fn text<'a>(a: &'a Ar<'a>, s: &'a str) -> &'a str { s }
    pub fn a<'a, I>(ar: &'a Ar<'a>, v: &'a [Vb<'a, I>]) -> Vec<&'a str> { let c = |b: &'a Vb<I>| text(ar, b.0); v.iter().map(|b| c(b)).collect() }
}
fn main() {}
