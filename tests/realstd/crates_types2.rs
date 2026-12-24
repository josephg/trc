// What newer versions of tokio, futures-util, time-macros, unicode-width and serde_with do.
use std::{fmt::{self, Debug}, future::Future, marker::{PhantomData, PhantomPinned}, pin::Pin};

// pin-project-lite 0.2.19: an auto trait of an associated type that an impl gives for all parameters.
mod pinned {
    pub type FieldsOf<T> = <Helper<T> as HelperTrait>::Actual;
    pub trait HelperTrait { type Actual: ?Sized; }
    pub struct Helper<T: ?Sized>(T);
    impl<T: ?Sized> HelperTrait for Helper<T> { type Actual = T; }
    pub struct Always<T: ?Sized>(std::marker::PhantomData<T>);
    impl<T: ?Sized> Unpin for Always<T> {}
}
struct Lines<R> { reader: R, buf: Vec<u8> }
const _: () = {
    #[allow(dead_code)]
    struct Origin<'p, R> { lt: PhantomData<&'p ()>, reader: R, buf: pinned::Always<Vec<u8>> }
    impl<'p, R> Unpin for Lines<R> where pinned::FieldsOf<Origin<'p, R>>: Unpin {}
};
fn pin_param<R: Unpin>(l: &mut Lines<R>) -> usize { Pin::new(l).buf.len() }
fn pin_ref<T>(t: &mut T) -> usize { let mut l = Lines { reader: t, buf: vec![1, 2] }; let _ = &l.reader; Pin::new(&mut l).buf.len() }

// futures-util: `Debug` of types whose parameters only a bound of a blanket impl settles.
trait TryFut: Future { type Ok; type Error; }
impl<F: Future<Output = Result<T, E>>, T, E> TryFut for F { type Ok = T; type Error = E; }
#[derive(Debug)] struct IntoFut<F>(F);
impl<F: TryFut> Future for IntoFut<F> { type Output = Result<F::Ok, F::Error>; fn poll(self: Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> { todo!() } }
#[derive(Debug)] enum Maybe<F: TryFut> { Fut(F), Done(F::Ok), Gone }
struct All<F> where F: TryFut { elems: Pin<Box<[Maybe<IntoFut<F>>]>> }
impl<F> Debug for All<F> where F: TryFut + Debug, F::Ok: Debug, F::Error: Debug, F::Output: Debug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match *self { All { ref elems } => f.debug_struct("All").field("elems", elems).finish() } }
}

// time-macros: a trait's method named like one of the library for another `Option`; `&mut` within an array pattern.
struct Spanned<T>(T);
trait OptionExt<T> { fn transpose(self) -> Spanned<Option<T>>; }
impl<T> OptionExt<T> for Option<Spanned<T>> { fn transpose(self) -> Spanned<Option<T>> { match self { Some(x) => Spanned(Some(x.0)), None => Spanned(None) } } }
#[derive(Debug)] enum Item { Lit(Vec<u8>), Other }
fn merge(items: &mut Vec<Item>) {
    let mut i = 1;
    while i < items.len() {
        let pair = items.get_disjoint_mut([i - 1, i]).unwrap();
        match pair { [Item::Lit(a), Item::Lit(b)] => { a.append(b); items.remove(i); } _ => i += 1 }
    }
}

// serde_with_macros: `quote!` with a `cfg_attr` of which it only fills in the predicate.
macro_rules! words { ($($t:tt)*) => { stringify!($($t)*).split_whitespace().count() > 5 } }

// time: a constant of an impl's header that runs code of the library with an associated type of its own.
struct Config { digits: Option<std::num::NonZero<u8>> }
impl Config { const DEFAULT: Self = Self { digits: std::num::NonZero::new(9) }; const fn encode(&self) -> u32 { match self.digits { Some(x) => x.get() as u32, None => 0 } } }
const CONFIG: u32 = Config::DEFAULT.encode();
struct Format<const C: u32 = { Config::DEFAULT.encode() }>;
impl Format<CONFIG> { const DIGITS: u32 = CONFIG; }

// zerocopy: constants that are to be evaluated in the arguments of a trait, within a signature.
const fn hash_name(n: &str) -> i128 { let n = n.as_bytes(); let mut b = [0u8; 16]; let mut i = 0; while i < n.len() { b[i] = n[i]; i += 1; } i128::from_le_bytes(b) }
trait HasField<const F: i128> { type Type; fn project(p: *mut Self) -> *mut Self::Type; }
struct Head { a: u8, bc: u16 }
impl HasField<{ hash_name("a") }> for Head { type Type = u8; fn project(p: *mut Self) -> *mut <Self as HasField<{ hash_name("a") }>>::Type { unsafe { &raw mut (*p).a } } }
impl HasField<{ hash_name("bc") }> for Head { type Type = u16; fn project(p: *mut Self) -> *mut <Self as HasField<{ hash_name("bc") }>>::Type { unsafe { &raw mut (*p).bc } } }

fn main() {
    println!("{} {} {}", pin_param(&mut Lines { reader: 1, buf: vec![1] }), pin_ref(&mut 1), pin_ref(&mut PhantomPinned));
    let l: Box<[Maybe<IntoFut<std::future::Ready<Result<u8, i8>>>>]> = Box::new([Maybe::Done(1), Maybe::Gone, Maybe::Fut(IntoFut(std::future::ready(Ok(1))))]);
    println!("{:?}", All { elems: l.into() });
    println!("{:?} {:?} {:?}", Some(Spanned(4)).transpose().0, Some(Ok::<_, ()>(4)).transpose(), None::<Spanned<u8>>.transpose().0);
    let mut l = vec![Item::Lit(vec![1]), Item::Lit(vec![2]), Item::Other, Item::Lit(vec![3]), Item::Lit(vec![4]), Item::Lit(vec![])];
    merge(&mut l);
    println!("{l:?}");
    println!("{}", words! { #[cfg_attr(#condition, schemars(with = #x))] struct A; #[cfg_attr(any(a, #b), c)] fn f() {} });
    // unicode-width: what the closure says that it returns settles the integer of the first value.
    println!("{}", "abc".chars().rfold((0, 'x'), |(sum, last), c| -> (usize, char) { (sum.wrapping_add_signed(isize::from(c as i8 - last as i8)), c) }).0 as isize);
    let mut h = Head { a: 1, bc: 2 };
    unsafe { *<Head as HasField<{ hash_name("bc") }>>::project(&mut h) += 5; }
    println!("{} {} {}", <Format>::DIGITS, h.a, h.bc);
}
