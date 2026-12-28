//! `Told` and `ToldRef`: a value in a table that several threads read and write.
use crate::{glob::*, zeroed::Zeroed};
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
macro_rules! words { ($($t:ty: $atom:ident, $x:ident => $bits:expr, $b:ident => $of:expr;)*) => { $(
    impl Word for $t {
        type In = $atom;
        #[inline(always)]
        fn bits(self) -> <$atom as Atom>::Bits {
            let $x = self;
            $bits
        }
        #[inline(always)]
        fn of_bits($b: <$atom as Atom>::Bits) -> Self {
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
    GiverBits: AtomicU32, x => x.bits(), b => GiverBits::of_bits(b);
    AliasIs: AtomicU8, x => x as u8, b => {
        const READING: u8 = AliasIs::Reading as u8;
        const READ: u8 = AliasIs::Read as u8;
        const NOT_WELL_FORMED: u8 = AliasIs::NotWellFormed as u8;
        match b {
            READING => AliasIs::Reading,
            READ => AliasIs::Read,
            NOT_WELL_FORMED => AliasIs::NotWellFormed,
            _ => AliasIs::Unread,
        }
    };
    List: AtomicU64, x => x.bits(), b => List::of_bits(b);
    CloInBits: AtomicU64, x => x.bits(), b => CloInBits::of_bits(b);
    CloKind: AtomicU8, x => x as u8, b => {
        const ALL: [CloKind; 9] = {
            use CloKind::*;
            [Unread, FnOnce, FnMut, Fn, Async, Gen, AsyncGen, Coroutine, StaticCoroutine]
        };
        *ALL.get(b as usize).unwrap_or(&CloKind::Unread)
    };
    DiscIs: AtomicU8, x => x as u8, b => {
        const ALL: [DiscIs; 4] = [DiscIs::Unknown, DiscIs::Evaluating, DiscIs::Known, DiscIs::KnownWide];
        *ALL.get(b as usize).unwrap_or(&DiscIs::Unknown)
    };
    (u32, u32): AtomicU64, x => (x.0 as u64) << 32 | x.1 as u64, b => ((b >> 32) as u32, b as u32);
    usize: AtomicU64, x => x as u64, b => b as usize;
    bool: AtomicU8, x => x as u8, b => b != 0;
    FnId: AtomicU32, x => x.bits(), b => FnId::at(b);
    ModId: AtomicU32, x => x.bits(), b => ModId::at(b);
    ModuleRun: AtomicU64, x => (x.first.bits() as u64) << 32 | x.n as u64,
        b => ModuleRun { first: ModId::at((b >> 32) as u32), n: b as u32 };
    Holds: AtomicU8, x => x.bits(), b => Holds::of_bits(b);
    Nature: AtomicU8, x => x.bits(), b => Nature::of_bits(b);
    Ty: AtomicU32, x => x.bits(), b => Ty::of_bits(b);
    CallableBits: AtomicU32, x => x.bits(), b => CallableBits::of_bits(b);
    Layout: AtomicU64, x => x.pack(), b => Layout::unpack(b);
    // What to call, and an offset: `None` is 0.
    Option<(CodeRef, u32)>: AtomicU64, x => x.map_or(0, |(code, off)| (code.bits() as u64) << 32 | (off + 1) as u64),
        b => {
        (b != 0).then(|| (CodeRef::from_bits((b >> 32) as u32), b as u32 - 1))
    };
    ValueIs: AtomicU8, x => x as u8, b => {
        const EVALUATING: u8 = ValueIs::Evaluating as u8;
        const KNOWN: u8 = ValueIs::Known as u8;
        match b {
            KNOWN => ValueIs::Known,
            EVALUATING => ValueIs::Evaluating,
            _ => ValueIs::Unknown,
        }
    };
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
