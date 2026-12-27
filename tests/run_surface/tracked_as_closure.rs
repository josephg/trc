// A fn with `#[track_caller]` that is passed as a closure sees a method of the `Fn` traits as its caller, as with rustc.
use std::panic::Location;
type L = &'static Location<'static>;
#[track_caller]
fn own() -> L { Location::caller() }
struct S;
impl S { #[track_caller] fn m(&self) -> L { Location::caller() } }
trait T { #[track_caller] fn d(&self) -> L { Location::caller() } #[track_caller] fn r(&self) -> L; }
impl T for S { #[track_caller] fn r(&self) -> L { Location::caller() } }
fn show(n: &str, l: L) { println!("{n}: {}:{}:{}", l.file().rsplit("library/").next().unwrap(), l.line(), l.column()); }
fn once(f: impl FnOnce() -> L) -> L { f() }
fn muts(mut f: impl FnMut() -> L) -> L { f() }
fn shared(f: impl Fn() -> L) -> L { f() }
fn dynamic(f: &dyn Fn() -> L) -> L { f() }
fn boxed(f: Box<dyn FnOnce() -> L>) -> L { f() }
fn with<A>(a: A, f: impl FnOnce(A) -> L) -> L { f(a) }
fn pointer(f: fn() -> L) -> L { f() }
fn by_ref(f: &impl Fn() -> L) -> L { once(f) }
// Its own caller is not that of what it calls.
#[track_caller]
fn tracks_too(f: impl Fn() -> L) -> [L; 2] { [f(), Location::caller()] }
fn by_mut(f: &mut impl FnMut() -> L) -> L { once(f) }
fn wrapped(f: impl Fn() -> L) -> L { once(move || f()) }
fn main() {
    show("once", once(own));
    show("mut", muts(own));
    show("shared", shared(own));
    show("dynamic", dynamic(&own));
    show("boxed", boxed(Box::new(own)));
    show("by ref", by_ref(&own));
    show("by mut", by_mut(&mut own));
    show("wrapped", wrapped(own));
    let [a, b] = tracks_too(own);
    show("tracked in tracked", a);
    show("tracked in tracked, itself", b);
    show("closure", once(|| own()));
    show("method", with(&S, S::m));
    show("trait method", with(&S, S::r));
    show("default method", with(&S, S::d));
    show("generic trait method", with(&S, <S as T>::r));
    show("pointer", pointer(own));
    show("pointer as closure", once(own as fn() -> L));
    show("option", Some(&S).map(S::m).unwrap());
    let d: &dyn T = &S;
    show("object", d.r());
    show("object as closure", with(d, <dyn T>::r));
    #[cfg(panic = "unwind")]
    std::panic::set_hook(Box::new(|i| show("hook", i.location().unwrap())));
    #[cfg(panic = "unwind")]
    let _ = std::panic::catch_unwind(|| [None::<u8>].into_iter().map(Option::unwrap).count());
    let f = own;
    show("local", f());
}
// prints places
