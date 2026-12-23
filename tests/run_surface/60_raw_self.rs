// Methods whose `self` is a raw pointer.
#![feature(arbitrary_self_types_pointers)]
#![allow(dead_code, unused, incomplete_features)]
mod a {
    struct A(std::cell::UnsafeCell<u8>);
    impl A { unsafe fn load(self: *const Self) -> u8 { unsafe { *(*self).0.get() } } unsafe fn store(self: *mut Self, x: u8) { unsafe { *(*self).0.get() = x } } unsafe fn both(self: *const Self) -> u8 { unsafe { self.load() + 1 } } }
    struct G<T>(T); impl<T: Copy> G<T> { unsafe fn get(self: *const Self) -> T { unsafe { (*self).0 } } }
    pub fn main() { let mut a = A(3.into()); let p: *const A = &a; unsafe { assert!(p.load() == 3 && p.both() == 4); let m = &mut a as *mut A; m.store(7); assert!(m.load() == 7 && A::load(m) == 7 && (&raw const a).load() == 7); } let g = G(9u16); assert!(unsafe { (&raw const g).get() } == 9); }
}
fn main() { a::main(); }
