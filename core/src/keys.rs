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
