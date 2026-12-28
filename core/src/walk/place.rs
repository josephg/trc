//! Which module something is in, and where it is visible, as long as the modules of a chunk have no numbers of their
//! own. `enter::Mods` gives the final ones.
use crate::keys::ModId;

/// A module, as the walk that reads it knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Near {
    /// The module that has this number in the chunk. An expansion knows the final numbers, and it is one of these.
    Own(u32),
    /// So many levels out from where the chunk starts.
    Out(u32),
    /// This one, whose number is final.
    Final(ModId),
}
/// `Near` in 4 bytes: rows such as `Adt::module` hold it in place of a number until they are entered.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct ModuleRef(u32);

const KIND: u32 = 3 << 30;
const OUT: u32 = 1 << 30;
const FINAL: u32 = 2 << 30;
const PATH: u32 = 3 << 30;

impl ModuleRef {
    /// Module 0, which stands above all crates.
    pub const TOP: Self = ModuleRef(FINAL);
    /// Where a chunk starts.
    pub const START: Self = ModuleRef(OUT);

    pub fn own(number: u32) -> Self {
        debug_assert!(number & KIND == 0);
        ModuleRef(number)
    }
    pub fn out(levels: u32) -> Self {
        debug_assert!(levels & KIND == 0);
        ModuleRef(OUT | levels)
    }
    #[inline]
    pub fn get(self) -> Near {
        let number = self.0 & !KIND;
        match self.0 & KIND {
            0 => Near::Own(number),
            OUT => Near::Out(number),
            _ => Near::Final(ModId::at(number)),
        }
    }
    /// Of an expansion, which knows the final numbers.
    pub fn of(module: ModId) -> Self {
        Self::own(module.bits())
    }
    /// The number of a module that an expansion is in.
    #[inline]
    pub fn settled(self) -> ModId {
        debug_assert!(self.0 & KIND == 0, "a module of a chunk that has no number yet");
        ModId::at(self.0)
    }
    #[inline]
    pub fn in_row(self) -> ModId {
        ModId::at(self.0)
    }
    #[inline]
    pub fn of_row(module: ModId) -> Self {
        ModuleRef(module.bits())
    }
}

/// Where a name is visible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seen {
    /// In this module.
    In(ModuleRef),
    /// In the one that the path at this token names: `pub(in a::b)`, `pub(super)`.
    Path(u32),
}
/// `Seen` in 4 bytes, for rows such as `Adt::vis`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VisRef(u32);

impl VisRef {
    pub const EVERYWHERE: Self = VisRef::within(ModuleRef::TOP);

    pub const fn within(module: ModuleRef) -> Self {
        VisRef(module.0)
    }
    /// Within the module that has this final number.
    pub fn within_final(module: ModId) -> Self {
        VisRef(FINAL | module.bits())
    }
    pub fn path(at: u32) -> Self {
        debug_assert!(at & KIND == 0);
        VisRef(PATH | at)
    }
    #[inline]
    pub fn get(self) -> Seen {
        if self.0 & KIND == PATH {
            Seen::Path(self.0 & !KIND)
        } else {
            Seen::In(ModuleRef(self.0))
        }
    }
    #[inline]
    pub fn in_row(self) -> ModId {
        ModId::at(self.0)
    }
    #[inline]
    pub fn of_row(vis: ModId) -> Self {
        VisRef(vis.bits())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_and_read_again() {
        assert_eq!(ModuleRef::own(7).get(), Near::Own(7));
        assert_eq!(ModuleRef::out(0), ModuleRef::START);
        assert_eq!(ModuleRef::out(3).get(), Near::Out(3));
        assert_eq!(ModuleRef::TOP.get(), Near::Final(ModId::TOP));
        assert_eq!(VisRef::path(12).get(), Seen::Path(12));
        assert_eq!(VisRef::EVERYWHERE.get(), Seen::In(ModuleRef::TOP));
        for module in [ModuleRef::own(1), ModuleRef::out(2), ModuleRef::TOP] {
            assert_eq!(ModuleRef::of_row(module.in_row()), module);
            assert_eq!(VisRef::of_row(VisRef::within(module).in_row()).get(), Seen::In(module));
        }
    }
}
