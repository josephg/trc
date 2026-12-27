//! What the numbers in the tables of `G` stand for, as types. One that may be a row of several tables is an enum; where
//! it lies in a table it has a packed form, which nobody sees outside of here.

/// Whose an associated or opaque type is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Giver {
    /// `type T;` in this trait, or what an `impl Trait` in the result of one of its fns stands for.
    Trait(u32),
    /// The `impl Trait` in the result of this fn.
    Fn(u32),
    /// The same in an alias, while no fn is known that says what it is.
    Alias,
}
/// `Giver` in 4 bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct GiverBits(u32);
impl GiverBits {
    /// Not of a trait.
    const OPAQUE: u32 = 1 << 31;
    const ALIAS: u32 = u32::MAX;
    #[inline]
    pub fn get(self) -> Giver {
        if self.0 & Self::OPAQUE == 0 {
            Giver::Trait(self.0)
        } else if self.0 == Self::ALIAS {
            Giver::Alias
        } else {
            Giver::Fn(self.0 & !Self::OPAQUE)
        }
    }
    /// The trait, if it is of one.
    #[inline(always)]
    pub fn as_trait(self) -> Option<u32> {
        (self.0 & Self::OPAQUE == 0).then_some(self.0)
    }
    /// The same where it is known to be of one, as opaque types were sorted out before.
    #[inline]
    #[track_caller]
    pub fn expect_trait(self) -> u32 {
        #[cold]
        #[inline(never)]
        #[track_caller]
        fn opaque(of: Giver) -> ! {
            panic!("an opaque type is taken for one of a trait: {of:?}")
        }
        match self.as_trait() {
            Some(tr) => tr,
            None => opaque(self.get()),
        }
    }
    #[inline]
    pub fn as_fn(self) -> Option<u32> {
        match self.get() {
            Giver::Fn(f) => Some(f),
            _ => None,
        }
    }
    #[inline(always)]
    pub fn is_opaque(self) -> bool {
        self.0 & Self::OPAQUE != 0
    }
    /// Is it an associated type of this trait?
    #[inline(always)]
    pub fn is_trait(self, tr: u32) -> bool {
        debug_assert!(tr & Self::OPAQUE == 0 || tr == crate::glob::NONE);
        !self.is_opaque() && self.0 == tr
    }
}
impl From<Giver> for GiverBits {
    #[inline]
    fn from(x: Giver) -> Self {
        let bits = match x {
            Giver::Trait(tr) => tr,
            Giver::Fn(f) => Self::OPAQUE | f,
            Giver::Alias => Self::ALIAS,
        };
        debug_assert!(Self(bits).get() == x);
        GiverBits(bits)
    }
}

/// What a fn or a constant is an item of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Home {
    /// Of a module, a block or a type itself.
    Own,
    /// Declared by this trait.
    Trait(u32),
    /// Of this impl of a trait, a row of `G::timpls`.
    Impl(u32),
}
/// `Home` in 4 bytes. All bits 0 is `Own`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct HomeBits(u32);
impl HomeBits {
    pub const OWN: HomeBits = HomeBits(0);
    const IMPL: u32 = 1 << 31;
    #[inline]
    pub fn get(self) -> Home {
        match self.0 {
            0 => Home::Own,
            x if x & Self::IMPL != 0 => Home::Impl(x & !Self::IMPL),
            x => Home::Trait(x - 1),
        }
    }
    /// The trait that declares it.
    #[inline(always)]
    pub fn as_trait(self) -> Option<u32> {
        // With 0 for `Own` this is one comparison.
        (self.0.wrapping_sub(1) < Self::IMPL - 1).then(|| self.0 - 1)
    }
    /// The impl of a trait that it is in.
    #[inline(always)]
    pub fn as_impl(self) -> Option<u32> {
        (self.0 & Self::IMPL != 0).then_some(self.0 & !Self::IMPL)
    }
    #[inline(always)]
    pub fn is_impl(self) -> bool {
        self.0 & Self::IMPL != 0
    }
    /// The same as `as_impl` and `as_trait` where it is known to be of one.
    #[inline]
    #[track_caller]
    pub fn expect_impl(self) -> u32 {
        match self.as_impl() {
            Some(im) => im,
            None => self.is_other(),
        }
    }
    #[inline]
    #[track_caller]
    pub fn expect_trait(self) -> u32 {
        match self.as_trait() {
            Some(tr) => tr,
            None => self.is_other(),
        }
    }
    #[cold]
    #[inline(never)]
    #[track_caller]
    fn is_other(self) -> ! {
        panic!("an item is taken for one of another kind: {:?}", self.get())
    }
    #[inline(always)]
    pub fn is_own(self) -> bool {
        self.0 == 0
    }
}
impl From<Home> for HomeBits {
    #[inline]
    fn from(x: Home) -> Self {
        let bits = match x {
            Home::Own => 0,
            Home::Trait(tr) => tr + 1,
            Home::Impl(im) => Self::IMPL | im,
        };
        debug_assert!(Self(bits).get() == x);
        HomeBits(bits)
    }
}
// SAFETY: trait 0, and `Own`.
unsafe impl crate::zeroed::Zeroed for GiverBits {}
unsafe impl crate::zeroed::Zeroed for HomeBits {}
