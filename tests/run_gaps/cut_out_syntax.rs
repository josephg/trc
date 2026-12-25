// Syntax of all kinds in what a `cfg` cuts out: it is read, but nothing is looked up in it.
#![allow(dead_code)]
trait Tr<'a> { fn f(&self) -> u8 { 1 } }
trait Plain { const N: usize = 2; #[cfg(any())] type Gone<'a>: Unknown<'a, Item = dyn Other> where Self: 'a; }
impl Plain for u8 { #[cfg(any())] type Gone<'a> = &'a Missing; }
// Bounds that differ in more than lifetimes, or not at all.
fn same<'a, T: Tr<'a> + Tr<'a>>(t: T) -> u8 { t.f() }
fn all<T: for<'a> Tr<'a> + for<'b> Tr<'b>>(t: T) -> u8 { t.f() }
fn two<'a, 'b, T, U>(t: T, u: U) -> u8 where T: Tr<'a>, U: Tr<'b> { t.f() + u.f() }
fn refs<'a, T>(_: &'a T) -> u8 where &'a T: Copy, &'a mut T: Sized { 5 }
impl Tr<'_> for u8 {}
trait Named { fn name(&self) -> u8 { 9 } }
impl Named for u8 {}
struct One<'a, T: ?Sized + 'a>(&'a T);
fn one(x: One<dyn Named>) -> u8 { x.0.name() }
fn assoc(x: &mut dyn Iterator<Item = Box<dyn Named>>) -> u8 { x.next().unwrap().name() }

#[cfg(any())]
mod gone {
    #![allow(unknown_lint_of_nobody)]
    use super::{self as up, *};
    pub(in crate::gone) unsafe extern "C" fn f<'a, const N: usize, T: ?Sized + for<'b> Fn(&'b T) -> [u8; N]>(x: &'a mut T, _: ...) -> impl Tr<'a> + use<'a, T> where [T; N]: Sized, { loop {} }
    impl<'a, T: Unknown> Send for Gone<{ 1 + 2 }, -3, 'a, dyn Fn() -> u8 + 'a> {}
    fn g() {
        let Some(x) = a.b.0.1 else { return };
        if let [first, .., last @ (1..=5 | 7..)] = c { }
        while let Ok(x) | Err(x) = f(|a, &b: &u8| -> u8 { a << b }) {}
        match x { ref mut a @ Some(_) if let Some(b) = a => {}, A::B { c, d: 1..2, .. } | &(..) => return, -1 => break 'a, _ => {} }
        let y = <Vec<Vec<u8>> as IntoIterator>::into_iter as fn(_) -> _;
        let z = (x as usize) < 3 && (y as u8) << 2 >= 1;
        'a: loop { break 'a async move { x.await? }; }
        x.y[1..][..2] = S { a, b: 1, ..Default::default() }.c;
        #[inline] || 1; unsafe { *(&raw const x) } ; const { 1 };
        macro_rules! m { ($($a:tt)*) => { $($a)+* } }
        return;;
    }
}

// Long files are read in pieces that end behind a `}` like these: tests/chunks.sh.
#[cfg(any())]
mod pieces {
fn f() {
    if a {
}
}
fn g() { h(1,
2); }
fn i() { match x {
1 => {
}
2 => {
}
}
}
}

fn main() {
    #[cfg(any())]
    { let x: Unknown = nothing::<{ 3 }>(1, "2", b'3', 4.0e5_f32, r#"6"#)?; }
    #[cfg(any())]
    let (a, ref b): (u8, _) = (1, 2) else { panic!() };
    let v = cfg_select! { any() => { [1, 2].unknown() } _ => 7u8 };
    let t: cfg_select! { any() => { &'static [Unknown] } _ => { u8 } } = 8;
    let p = match t { cfg_select! { any() => { 1 | 2 } _ => { 8 } } => 1, _ => 0 };
    println!("{} {} {} {} {} {}", same(1u8), all(1u8), two(1u8, 2u8), refs(&1), one(One(&1u8)), assoc(&mut vec![Box::new(1u8) as Box<dyn Named>].into_iter()));
    println!("{v} {t} {p} {}", u8::N);
}
