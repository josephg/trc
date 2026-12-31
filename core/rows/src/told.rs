//! `Told` and `ToldRef`: a value in a table that several threads read and write.
use crate::{key::{Key, Maybe}, zeroed::Zeroed};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, AtomicU8, Ordering, Ordering::*};

/// An atomic number.
pub trait Atom {
    type Bits: Copy;
    fn new(bits: Self::Bits) -> Self;
    fn load(&self, order: Ordering) -> Self::Bits;
    fn store(&self, bits: Self::Bits, order: Ordering);
}
macro_rules! atoms { ($($atom:ident $bits:ident)*) => { $(
    impl Atom for $atom {
        type Bits = $bits;
        #[inline(always)]
        fn new(bits: $bits) -> Self {
            $atom::new(bits)
        }
        #[inline(always)]
        fn load(&self, order: Ordering) -> $bits {
            self.load(order)
        }
        #[inline(always)]
        fn store(&self, bits: $bits, order: Ordering) {
            self.store(bits, order)
        }
    }
)* } }
atoms! { AtomicU8 u8 AtomicU32 u32 AtomicU64 u64 }

/// What fits in an atomic number. The bits 0 are what a new row of a table has.
pub trait Word: Copy {
    type In: Atom;
    fn bits(self) -> <Self::In as Atom>::Bits;
    fn of_bits(bits: <Self::In as Atom>::Bits) -> Self;
}
/// How a type lies in a `Told`: `Type: Atom, value => its bits, bits => the value;`
#[macro_export]
macro_rules! words { ($($t:ty: $atom:ident, $x:ident => $bits:expr, $b:ident => $of:expr;)*) => { $(
    impl $crate::told::Word for $t {
        type In = $atom;
        #[inline(always)]
        fn bits(self) -> <$atom as $crate::told::Atom>::Bits {
            let $x = self;
            $bits
        }
        #[inline(always)]
        fn of_bits($b: <$atom as $crate::told::Atom>::Bits) -> Self {
            $of
        }
    }
)* } }
/// `None` is 0, as in a `Maybe`.
impl<K: Key> Word for Option<K> {
    type In = AtomicU32;
    #[inline(always)]
    fn bits(self) -> u32 {
        Maybe::from(self).bits()
    }
    #[inline(always)]
    fn of_bits(bits: u32) -> Self {
        Maybe::of_bits(bits).get()
    }
}
words! {
    u8: AtomicU8, x => x, b => b;
    u32: AtomicU32, x => x, b => b;
    i64: AtomicU64, x => x as u64, b => b as i64;
    (u32, u32): AtomicU64, x => (x.0 as u64) << 32 | x.1 as u64, b => ((b >> 32) as u32, b as u32);
    usize: AtomicU64, x => x as u64, b => b as usize;
    bool: AtomicU8, x => x as u8, b => b != 0;
}

/// A value that any thread may read and write at any time. It takes as much room as `T` does.
#[repr(transparent)]
pub struct Told<T: Word>(T::In, PhantomData<T>);
// SAFETY: it is an atomic number, of which `Word::of_bits` makes a value, whatever it is.
unsafe impl<T: Word> Zeroed for Told<T> where T::In: Zeroed {}
impl<T: Word> Told<T> {
    #[inline]
    pub fn new(x: T) -> Self {
        Told(T::In::new(x.bits()), PhantomData)
    }
    /// With all that was written before it was `set`.
    #[inline(always)]
    pub fn get(&self) -> T {
        T::of_bits(self.0.load(Acquire))
    }
    #[inline(always)]
    pub fn set(&self, x: T) {
        self.0.store(x.bits(), Release)
    }
    /// The value alone: nothing that another thread has written before it needs to be there.
    #[inline(always)]
    pub fn peek(&self) -> T {
        T::of_bits(self.0.load(Relaxed))
    }
    /// As `set`, where others only `peek`.
    #[inline(always)]
    pub fn put(&self, x: T) {
        self.0.store(x.bits(), Relaxed)
    }
}
impl Told<u8> {
    /// Adds these bits; others may be adding more.
    #[inline]
    pub fn mark(&self, bits: u8) {
        self.0.fetch_or(bits, Relaxed);
    }
    #[inline]
    pub fn unmark(&self, bits: u8) {
        self.0.fetch_and(!bits, Relaxed);
    }
}
/// What it is now.
/// What a new row of a table has.
impl<T: Word + Default> Default for Told<T> {
    fn default() -> Self {
        Told::new(T::default())
    }
}
impl<T: Word> Clone for Told<T> {
    fn clone(&self) -> Self {
        Self::new(self.get())
    }
}

/// Something that is made once and stays, and is told to other threads later, or never.
#[repr(transparent)]
pub struct ToldRef<T: 'static>(AtomicPtr<T>, PhantomData<&'static T>);
// SAFETY: null, which `get` says is nothing.
unsafe impl<T> Zeroed for ToldRef<T> {}
impl<T> ToldRef<T> {
    pub const NOTHING: Self = ToldRef(AtomicPtr::new(std::ptr::null_mut()), PhantomData);
    pub fn new(x: Option<&'static T>) -> Self {
        ToldRef(AtomicPtr::new(x.map_or(std::ptr::null_mut(), |x| std::ptr::from_ref(x).cast_mut())), PhantomData)
    }
    #[inline(always)]
    pub fn get(&self) -> Option<&'static T> {
        // SAFETY: null, or what `new`, `set` or `get_or_set` was given: a `&'static T`.
        unsafe { self.0.load(Acquire).as_ref() }
    }
    #[inline]
    pub fn set(&self, x: &'static T) {
        self.0.store(std::ptr::from_ref(x).cast_mut(), Release)
    }
    pub fn forget(&self) {
        self.0.store(std::ptr::null_mut(), Release)
    }
    /// What is there, or if that is nothing `x`: all threads get the same.
    pub fn get_or_set(&self, x: &'static T) -> &'static T {
        let new = std::ptr::from_ref(x).cast_mut();
        match self.0.compare_exchange(std::ptr::null_mut(), new, AcqRel, Acquire) {
            Ok(_) => x,
            // SAFETY: as in `get`, and it is not null.
            Err(there) => unsafe { &*there },
        }
    }
}
impl<T> Clone for ToldRef<T> {
    fn clone(&self) -> Self {
        Self::new(self.get())
    }
}
#[test]
fn all_threads_get_the_same() {
    let l: Vec<ToldRef<usize>> = (0..100).map(|_| ToldRef::new(None)).collect();
    let of = &|me: usize| -> Vec<usize> { l.iter().map(|x| *x.get_or_set(Box::leak(Box::new(me)))).collect() };
    let got: Vec<_> = std::thread::scope(|s| {
        let l: Vec<_> = (1..5).map(|me| s.spawn(move || of(me))).collect();
        l.into_iter().map(|x| x.join().unwrap()).collect()
    });
    assert!(got.iter().all(|x| *x == got[0]) && l.iter().all(|x| x.get().is_some()));
    l[0].forget();
    assert!(l[0].get().is_none() && l[1].clone().get().is_some());
}
#[test]
fn what_is_set_is_read() {
    for x in [ValueIs::Unknown, ValueIs::Evaluating, ValueIs::Known] {
        let told = Told::new(ValueIs::Unknown);
        told.set(x);
        assert!(told.get() == x && told.clone().peek() == x);
    }
    let marks = Told::new(0u8);
    marks.mark(5);
    marks.unmark(4);
    assert_eq!(marks.get(), 1);
}
