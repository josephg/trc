// Types of `extern` blocks have no size, and pointers to them are thin.
#![feature(extern_types, sized_hierarchy)]
use std::marker::PointeeSized;
use std::mem::size_of;
unsafe extern "C" {
    pub type Opaque;
    type Other;
}
mod m { unsafe extern "C" { pub type Hidden; } }
struct Tail { x: u8, y: u32, tail: Opaque }
struct Gen<T: PointeeSized> { x: u16, tail: T }
#[repr(transparent)] struct New(Opaque);
impl Opaque { fn first(&self) -> u8 { unsafe { *(self as *const Self as *const u8) } } }
trait Foo: PointeeSized { fn foo(&self) -> usize; fn name() -> &'static str { "foo" } }
impl Foo for Opaque { fn foo(&self) -> usize { self as *const Self as usize & 1 } }
impl Foo for Other { fn foo(&self) -> usize { 7 } fn name() -> &'static str { "other" } }
unsafe impl Sync for Other {}
unsafe impl Send for Other {}
fn thin<T: PointeeSized>() -> bool { size_of::<*const T>() == size_of::<usize>() && size_of::<&T>() == size_of::<usize>() && size_of::<Option<&mut T>>() == size_of::<usize>() }
fn call<T: PointeeSized + Foo>(t: &T) -> (usize, &'static str) { (t.foo(), T::name()) }
fn sync<T: PointeeSized + Sync + Send>(_: *const T) -> u8 { 1 }
fn addr<T: PointeeSized>(p: *const T) -> usize { p as *const () as usize }
struct Handle<'a>(&'a Opaque);
fn main() {
    println!("{} {} {} {} {} {}", thin::<Opaque>(), thin::<Tail>(), thin::<Gen<Opaque>>(), thin::<Gen<Gen<Opaque>>>(), thin::<New>(), thin::<m::Hidden>());
    let b = [9u8, 8, 7, 6, 5, 4, 3, 2];
    let o: &Opaque = unsafe { &*(&raw const b as *const Opaque) };
    let h = Handle(o);
    println!("{} {} {:?}", o.first(), h.0.first(), call(h.0).1);
    let p = &raw const b as *const Other;
    println!("{:?} {} {}", call(unsafe { &*p }), sync(p), addr(p) == &raw const b as usize);
    println!("{:#x} {:#x}", (0x1234 as *const Tail) as usize, (0x1234 as *mut Gen<Gen<Opaque>>) as usize);
    let n = [1u32, 2, 3, 4];
    let t = unsafe { &*(&raw const n as *const Tail) };
    println!("{}", t.y == 1 || t.y == 2);
    let _ = t.x;
    let n: &New = unsafe { &*(&raw const b as *const New) };
    println!("{}", n.0.first());
    let q: std::ptr::NonNull<Opaque> = o.into();
    println!("{}", unsafe { q.as_ref() }.first());
}
