// What may go through `catch_unwind` without `AssertUnwindSafe`; what has been cloned is dropped if a later clone panics.
use std::{panic::{catch_unwind, RefUnwindSafe, UnwindSafe}, rc::Rc, sync::{atomic::AtomicPtr, Arc, Once}, cell::Cell, ptr::NonNull};
fn both<T: UnwindSafe + RefUnwindSafe>() {} fn one<T: UnwindSafe>() {}
struct S(Rc<()>); impl Clone for S { fn clone(&self) -> Self { if Rc::strong_count(&self.0) == 7 { panic!("oops"); } S(self.0.clone()) } }
fn main() {
    one::<Box<Cell<u8>>>(); one::<Vec<Cell<u8>>>(); one::<Box<dyn FnOnce() + UnwindSafe>>(); one::<Cell<u8>>(); both::<&AtomicPtr<u8>>(); one::<&Once>(); one::<NonNull<[u8]>>();
    both::<Rc<u8>>(); both::<Arc<str>>(); both::<Vec<Rc<String>>>(); both::<Box<[u8]>>(); both::<Option<Arc<Vec<u8>>>>(); one::<std::vec::IntoIter<u8>>(); one::<Rc<dyn Fn() + RefUnwindSafe>>();
    let c = Rc::new(());
    let d = c.clone(); println!("{} {}", catch_unwind(move || { let _ = (S(d.clone()), S(d.clone()), S(d.clone()), S(d)).clone(); }).is_err(), Rc::strong_count(&c));
    let d = c.clone(); println!("{} {}", catch_unwind(move || { let _ = [S(d.clone()), S(d.clone()), S(d.clone()), S(d)].clone(); }).is_err(), Rc::strong_count(&c));
}
