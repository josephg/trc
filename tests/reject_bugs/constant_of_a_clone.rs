// The constants that a `clone` names need a value also where no branch leads, whatever it is a part of.
macro_rules! small {
    ($name:ident, $fails:item) => {
        struct $name<T>(T);
        impl<T: Copy> Clone for $name<T> {
            fn clone(&self) -> Self {
                let () = Self::OK;
                $name(self.0)
            }
        }
        $fails
    };
}
small!(Alone, impl<T> Alone<T> {
    const OK: () = assert!(size_of::<T>() > 4); //~ ERROR evaluation panicked
});
small!(InTuple, impl<T> InTuple<T> {
    const OK: () = assert!(size_of::<T>() > 4); //~ ERROR evaluation panicked
});
small!(InArray, impl<T> InArray<T> {
    const OK: () = assert!(size_of::<T>() > 4); //~ ERROR evaluation panicked
});
small!(ByPointer, impl<T> ByPointer<T> {
    const OK: () = assert!(size_of::<T>() > 4); //~ ERROR evaluation panicked
});
small!(InClosure, impl<T> InClosure<T> {
    const OK: () = assert!(size_of::<T>() > 4); //~ ERROR evaluation panicked
});
fn again<C: Clone>(c: &C) -> C {
    c.clone()
}
fn main() {
    if false {
        again(&Alone(1u8));
        again(&(InTuple(1u8), 2));
        again(&[InArray(1u8)]);
        let f: fn(&(ByPointer<u8>, i32)) -> (ByPointer<u8>, i32) = Clone::clone;
        f(&(ByPointer(1), 2));
        let held = InClosure(1u8);
        again(&move || {
            let held = &held;
            held.0
        });
    }
}
