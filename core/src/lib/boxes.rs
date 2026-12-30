// What drops a `Box` with what is in it; the compiler adds this module to alloc. The `drop` that alloc has itself only
// frees the memory: rustc puts the rest around it.
mod boxes_ {
    use crate::{alloc::Allocator, boxed::Box};
    use core::{marker::PhantomData, ops::Drop, ptr};

    #[lang = "box_drop"]
    trait BoxDrop {
        fn whole(&mut self);
    }
    impl<T: ?Sized, A: Allocator> BoxDrop for Box<T, A> {
        fn whole(&mut self) {
            // Also when the value panics.
            let rest = Rest(self);
            unsafe { ptr::drop_in_place(rest.0.0.as_ptr()) }
        }
    }
    struct Rest<'a, T: ?Sized, A: Allocator>(&'a mut Box<T, A>);
    impl<T: ?Sized, A: Allocator> Drop for Rest<'_, T, A> {
        fn drop(&mut self) {
            unsafe {
                Drop::drop(self.0);
                ptr::drop_in_place(&mut self.0.1);
            }
        }
    }
}
