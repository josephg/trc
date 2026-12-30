//! What only the words of errors need: things that are looked for once there is an error, and are kept as more of them
//! may ask.
use crate::fail::unless_wrong;
use crate::fx::Fx;
use crate::glob::*;
use crate::lex::{k, Token};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
pub struct Explaining {
    /// See importable.rs.
    pub importable: OnceLock<Vec<Vec<crate::importable::Place>>>,
    pub showing: OnceLock<crate::importable::Showing>,
    /// See similar.rs.
    pub names_of_modules: OnceLock<crate::similar::Names>,
    /// See typenames.rs.
    pub ambiguous: OnceLock<crate::typenames::Ambiguous>,
    /// By the `(` of each call in the bodies that are read again because of an error: what it calls, see around.rs.
    pub called: Mutex<HashMap<u32, crate::around::Called>>,
    /// See alike.rs.
    pub members: OnceLock<crate::fx::alike::Members>,
    pub other_names: OnceLock<crate::fx::alike::OtherNames>,
}

impl Fx<'_> {
    /// What `f` finds for a message, unless there is an error in what it reads. An `Fx` that stopped in the middle
    /// still knows something of that, and one of `with_kept` goes to the next who asks: so it begins anew.
    #[cold]
    pub fn unless_wrong<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let found = unless_wrong(|| f(self));
        if found.is_none() {
            self.anew();
        }
        found
    }
}

impl G {
    /// The trait that `e` says a field lacks, and where the `derive` names it that asks for it.
    #[cold]
    pub fn derive_asking(&self, e: &CompileError) -> Option<(TraitId, u32)> {
        if e.tok >= crate::X0 {
            return None;
        }
        let asked = e.more.as_ref().and_then(|more| more.unmet.as_ref()).map(|unmet| unmet.asked);
        let compared = e.has_code("E0369").then(|| TraitId::at(self.lang[La::EQ as usize].peek()));
        let tr = asked.or(compared)?;
        let place = unless_wrong(|| crate::requires::deriving(self, e.tok, tr)).flatten()?;
        Some((tr, place.tok))
    }
    /// The declaration around `q`, with its body.
    pub fn declaration(&self, q: u32) -> (u32, u32) {
        let ends = |word: u32| matches!(word.kind(), k::SEMI | k::LC | k::RC | k::EOF);
        let from = (1..q).rev().find(|q| ends(self.tok(*q))).unwrap_or(0);
        let mut to = q;
        while !ends(self.tok(to)) {
            to += match self.tok(to).kind() {
                k::LP | k::LB => self.tok(to).payload() + 1,
                _ => 1,
            };
        }
        if self.tok(to).kind() == k::LC {
            to += self.tok(to).payload();
        }
        (from, to)
    }
}
