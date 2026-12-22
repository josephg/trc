// Auto traits: structural, negative and own impls, cycles, closures, statics.
use std::cell::{Cell, UnsafeCell};
use std::marker::{PhantomData, PhantomPinned, Send, Sync, Unpin};
use std::panic::{AssertUnwindSafe, RefUnwindSafe, UnwindSafe};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: i32) { unsafe { putchar(c + 48); } }
fn send<T: Send>(_: T) -> i32 { 1 }
fn sync<T: Sync>(_: &T) -> i32 { 2 }
fn is_send<T: Send + ?Sized>() -> i32 { 3 }
fn is_sync<T: Sync>() -> i32 { 4 }
fn unpin<T: Unpin>() -> i32 { 5 }
fn us<T: UnwindSafe>() -> i32 { 6 }
fn rus<T: RefUnwindSafe>() -> i32 { 7 }
struct Own { c: UnsafeCell<i32>, p: *const u8 }
unsafe impl Sync for Own {}
unsafe impl Send for Own {}
static G: Own = Own { c: UnsafeCell::new(3), p: 0 as *const u8 };
struct Lock<T> { v: UnsafeCell<T> }
unsafe impl<T: Send> Sync for Lock<T> {}
static L: Lock<Cell<i32>> = Lock { v: UnsafeCell::new(Cell::new(5)) };
static mut RAW: *mut i32 = 0 as *mut i32;
struct List { v: i32, next: Option<&'static List> }
static A: List = List { v: 1, next: None };
static B: List = List { v: 2, next: Some(&A) };
struct Rec<T: 'static> { v: T, next: Option<&'static Rec<T>> }
struct Two<T: 'static> { a: Option<&'static Three<T>> }
struct Three<T: 'static> { b: Option<&'static Two<T>>, v: T }
struct Mark<T>(PhantomData<T>, i32);
enum E<T> { A(T), B { x: [T; 3] }, C }
fn generic<T: Send + Clone>(t: T) -> i32 { let u = t.clone(); send((t, 1)) + send(E::A(u)) + is_send::<Rec<i32>>() }
fn refs<T: Sync>(t: &T) -> i32 { send(t) + send(E::B { x: [t, t, t] }) }
trait Job { type Out: Send; fn run(self) -> Self::Out; }
fn spawn<F: FnOnce() -> T + Send, T: Send>(f: F) -> T { f() }
fn job<J: Job>(j: J) -> i32 { send(j.run()) }
struct J; impl Job for J { type Out = u8; fn run(self) -> u8 { 1 } }
unsafe trait Zeroable { fn z() -> i32; }
unsafe impl Zeroable for i32 { fn z() -> i32 { 8 } }
fn main() {
    p(send(1)); p(sync(&"a")); p(is_send::<&str>()); p(is_sync::<(i32, [u8; 4], fn(*mut u8))>());
    p(is_send::<Cell<i32>>()); p(is_send::<&mut Cell<i32>>()); p(is_sync::<Two<i32>>()); p(is_send::<Three<u8>>());
    p(is_send::<Mark<u8>>()); p(generic(5u8)); p(refs(&7));
    let k = 4; let mut m = 1; let s = [1, 2];
    p(spawn(|| k + s[1])); p(spawn(|| { m += 1; m })); p(spawn(move || send(s))); p(job(J));
    let f = || k; p(send(&f)); p(send(f));
    p(unpin::<&mut PhantomPinned>()); p(unpin::<Rec<i32>>()); p(us::<&i32>()); p(us::<AssertUnwindSafe<&mut i32>>()); p(rus::<&mut i32>());
    unsafe { p(*G.c.get()); *G.c.get() += 1; p(*G.c.get()); (*L.v.get()).set(9); p((*L.v.get()).get()); }
    p(B.v + B.next.unwrap().v); p(<i32 as Zeroable>::z()); let _ = G.p; p(is_send::<Lock<Own>>());
}
