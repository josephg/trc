// A union, `MaybeUninit` and `UnsafeCell` may hold a null: an `Option` around them is not passed and returned like one of what is in them.
use std::{cell::{Cell, RefCell, UnsafeCell}, mem::{size_of_val, ManuallyDrop, MaybeUninit}, num::NonZero, ptr::NonNull};
#[repr(transparent)] #[derive(Clone, Copy)] struct W<T>(T);
#[derive(Clone, Copy)] union U<T: Copy> { t: T }
enum R<T> { No, Yes(T) }
#[inline(never)] fn some<T>(t: T) -> Option<T> { Some(t) }
#[inline(never)] fn none<T>() -> Option<T> { None }
#[inline(never)] fn yes<T>(t: T) -> R<T> { R::Yes(t) }
#[inline(never)] fn or<T>(t: Option<T>, d: T) -> T { match t { None => d, Some(x) => x } }
#[inline(never)] fn back<T>(t: R<T>, d: T) -> T { if let R::Yes(x) = t { x } else { d } }
#[inline(never)] fn plain(t: MaybeUninit<&'static str>) -> Option<MaybeUninit<&'static str>> { Some(t) }
#[inline(never)] fn cell(t: Cell<&'static u32>) -> Option<Cell<&'static u32>> { Some(t) }
fn all<T, V: std::fmt::Debug>(n: &str, mk: impl Fn(bool) -> T, get: impl Fn(T) -> V) {
    let o = some(mk(true));
    println!("{n} {} {}", size_of_val(&o), size_of_val(&yes(mk(true))));
    println!("  {:?} {:?} {:?}", get(o.unwrap()), get(or(some(mk(true)), mk(false))), get(or(none(), mk(false))));
    println!("  {:?} {:?}", get(back(yes(mk(true)), mk(false))), get(back(R::No, mk(false))));
    let f: fn(T) -> Option<T> = some; let g: fn(Option<T>, T) -> T = or;
    println!("  {:?}", get(g(f(mk(true)), mk(false))));
}
fn main() {
    let s = |b| if b { "ab" } else { "cde" };
    static A: u32 = 7; static B: u32 = 8;
    let r = |b| if b { &A } else { &B };
    all("mu str", |b| MaybeUninit::new(s(b)), |x| unsafe { x.assume_init() });
    all("mu ref", |b| MaybeUninit::new(r(b)), |x| unsafe { x.assume_init() });
    all("w mu", |b| W(MaybeUninit::new(s(b))), |x| unsafe { x.0.assume_init() });
    all("mu w", |b| MaybeUninit::new(W(s(b))), |x| unsafe { x.assume_init().0 });
    all("union", |b| U { t: s(b) }, |x| unsafe { x.t });
    all("union ref", |b| U { t: r(b) }, |x| unsafe { x.t });
    all("unsafe cell", |b| UnsafeCell::new(s(b)), |x| x.into_inner());
    all("cell", |b| Cell::new(r(b)), |x| x.get());
    all("w cell", |b| W(Cell::new(s(b))), |x| x.0.get());
    all("refcell", |b| RefCell::new(r(b)), |x| x.into_inner());
    all("mu null", |b| MaybeUninit::new(if b { std::ptr::null::<u8>() } else { NonNull::dangling().as_ptr() }), |x| unsafe { x.assume_init().is_null() });
    all("mu nonzero", |b| MaybeUninit::new(NonZero::new(b as u32 + 4).unwrap()), |x| unsafe { x.assume_init() });
    all("cell nonnull", |b| Cell::new(NonNull::from(r(b))), |x| unsafe { *x.get().as_ref() });
    // These do.
    all("md", |b| ManuallyDrop::new(s(b)), |x| ManuallyDrop::into_inner(x));
    all("w", |b| W(W(r(b))), |x| x.0.0);
    all("box", |b| Box::new(s(b)), |x| *x);
    let p = plain(MaybeUninit::new("xyz")); println!("{} {}", size_of_val(&p), unsafe { p.unwrap().assume_init() });
    println!("{:?}", cell(Cell::new(&A)));
}
