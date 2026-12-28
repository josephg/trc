//! What is known of a token that a macro made, beside the token itself: `Side`, which is one word in the table
//! `G::side`. Only this file knows how it is packed.
//!
//! In front of an expansion there are two tokens for each of its contexts. The first is the call, and beside it is the
//! context or place of the macro's own tokens that this context stands for; the second says which macro it is, and has
//! a `BodyOf` beside it.
use crate::keys::ModId;
use crate::{glob::G, lex::Token, load::X0};

/// The tokens that one expansion wrote itself, and not got as arguments: by the first of the two tokens for it. A macro
/// that others made can have written tokens of several contexts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Context(pub u32);

/// Where a token is from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// It was copied from here.
    Place(u32),
    /// The body of a macro wrote it.
    Body(Context),
}
impl Origin {
    #[inline]
    pub fn place(self) -> Option<u32> {
        match self {
            Origin::Place(q) => Some(q),
            Origin::Body(_) => None,
        }
    }
    #[inline]
    pub fn context(self) -> Option<Context> {
        match self {
            Origin::Place(_) => None,
            Origin::Body(c) => Some(c),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Side {
    pub origin: Origin,
    /// It is a name or lifetime with an `r#`. Of a token that was copied from the source the text says it as well.
    pub is_raw: bool,
}
impl Side {
    const IN_BODY: u32 = 1 << 31;
    const RAW: u32 = 1 << 30;
    #[inline]
    pub fn place(q: u32) -> Side {
        Side { origin: Origin::Place(q), is_raw: false }
    }
    #[inline]
    pub fn body(c: Context) -> Side {
        Side { origin: Origin::Body(c), is_raw: false }
    }
    /// That of the call in front of an expansion: the tokens of the macro are of `c`, or from the source.
    pub fn within(c: Option<Context>) -> Side {
        c.map_or(Side::place(0), Side::body)
    }
    #[inline]
    pub fn pack(self) -> u32 {
        let (at, kind) = match self.origin {
            Origin::Place(q) => (q, 0),
            Origin::Body(c) => (c.0, Self::IN_BODY),
        };
        debug_assert!(at < Self::RAW, "no position: {at:#x}");
        at | kind | if self.is_raw { Self::RAW } else { 0 }
    }
    #[inline]
    pub fn read(word: u32) -> Side {
        let at = word & !(Self::IN_BODY | Self::RAW);
        let origin = if word & Self::IN_BODY == 0 {
            Origin::Place(at)
        } else {
            Origin::Body(Context(at))
        };
        Side { origin, is_raw: word & Self::RAW != 0 }
    }
}

/// The macro that has written an expansion: where its body opens, 0 for what no text has, and `Macro::inner`.
#[derive(Clone, Copy, PartialEq)]
pub struct BodyOf {
    pub open: u32,
    pub inner: bool,
}
impl BodyOf {
    const INNER: u32 = 1 << 30;
    /// The tokens come from no text.
    pub const NO_TEXT: BodyOf = BodyOf { open: 0, inner: false };
    pub fn pack(self) -> u32 {
        debug_assert!(self.open < Self::INNER, "no position: {:#x}", self.open);
        self.open | if self.inner { Self::INNER } else { 0 }
    }
    fn read(word: u32) -> BodyOf {
        BodyOf { open: word & !Self::INNER, inner: word & Self::INNER != 0 }
    }
}

/// Where a macro is defined: names in its rules may mean what they do there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DefinedIn {
    /// It is a `macro_rules!` outside of fns, or none that has rules.
    Items,
    /// It is a `macro_rules!` in a fn, with this number in `X::locals`: it sees variables and labels of that.
    Body(u32),
    /// It is a `macro` in this module, and sees its names.
    Module(ModId),
}
impl DefinedIn {
    const MODULE: u32 = 1 << 25;
    const ITEMS: u32 = (1 << 26) - 1;
    /// It has room in the payload of a token.
    pub fn pack(self) -> u32 {
        match self {
            DefinedIn::Items => Self::ITEMS,
            DefinedIn::Body(number) => number,
            DefinedIn::Module(module) => Self::MODULE | module.bits(),
        }
    }
    pub fn read(word: u32) -> DefinedIn {
        match word {
            Self::ITEMS => DefinedIn::Items,
            Self::MODULE.. => DefinedIn::Module(ModId::at(word - Self::MODULE)),
            _ => DefinedIn::Body(word),
        }
    }
}

impl G {
    /// All that is beside the token at `q` of an expansion: for whoever copies it.
    #[inline]
    pub fn side_of(&self, q: u32) -> Side {
        Side::read(self.side.get(q as usize))
    }
    /// Where the token at `q` is from; one of the source is from itself.
    #[inline]
    pub fn origin(&self, q: u32) -> Origin {
        if q < X0 {
            Origin::Place(q)
        } else {
            self.side_of(q).origin
        }
    }
    /// The context of the token at `q`, if a macro wrote it.
    #[inline]
    pub fn ctx(&self, q: u32) -> Option<Context> {
        self.origin(q).context()
    }
    /// Which macro wrote the tokens of `c`.
    pub fn body_of(&self, c: Context) -> BodyOf {
        BodyOf::read(self.side.get(c.0 as usize + 1))
    }
    /// The call whose expansion has them.
    #[inline]
    pub fn call_of(&self, c: Context) -> u32 {
        self.tok(c.0)
    }
    /// Where that macro is defined.
    #[inline]
    pub fn defined_in(&self, c: Context) -> DefinedIn {
        DefinedIn::read(self.tok(c.0 + 1).payload())
    }
}

#[test]
fn packs_what_it_reads() {
    let last = (1 << 30) - 1;
    for origin in [Origin::Place(0), Origin::Place(last), Origin::Body(Context(X0)), Origin::Body(Context(last))] {
        for is_raw in [false, true] {
            let side = Side { origin, is_raw };
            assert_eq!(Side::read(side.pack()), side);
        }
    }
    for home in [
        DefinedIn::Items,
        DefinedIn::Body(0),
        DefinedIn::Body(7),
        DefinedIn::Module(ModId::TOP),
        DefinedIn::Module(ModId::at(7)),
    ] {
        assert_eq!(DefinedIn::read(home.pack()), home);
    }
}
