//! What rustc says of a method that a type does not have: whose method it is instead, which bounds keep it away, which
//! trait has one of that name, or what else may have been meant. The choice, the order and the words are those of
//! `rustc_hir_typeck::method::suggest` (MIT or Apache-2.0). Only made when an error is certain and the body is read
//! once more for it; see recover.rs.
use super::*;
use crate::fail::{Applicability, Edit, Labelled, Remark};
use crate::marks::Extent;
use crate::similar::note;
use crate::{attr, spans, X0};

/// A call of a method, by the token of its name, and what it is on.
pub(super) struct Called {
    pub name: u32,
    pub on: Ty,
}

fn help(text: impl Into<String>, edits: Vec<Edit>, applicability: Applicability) -> Remark {
    Remark {
        level: "help",
        text: text.into(),
        ways: vec![edits],
        applicability,
        ..Remark::default()
    }
}

impl Fx<'_> {
    pub(super) fn kind_in_message(&self, ty: Ty) -> &'static str {
        let known = self.norm(ty, false);
        if self.is_type_param(known) {
            return "type parameter";
        }
        self.prefix(known)
    }
    pub(super) fn is_type_param(&self, ty: Ty) -> bool {
        mods(ty) == 0 && ty.is_param()
    }
    pub(super) fn without_references(&self, ty: Ty) -> Ty {
        let mut ty = self.sh(ty);
        while mods(ty) != 0 && self.der(ty).0 <= MUTREF {
            ty = self.sh(self.der(ty).1);
        }
        ty
    }
    /// `error`: a value that is an `is` should be a `want`. It comes from `.clone()` of a reference to a type that has
    /// no `Clone`: the reference was cloned.
    pub(super) fn with_cloned_reference(&self, want: Ty, is: Ty, error: CompileError) -> CompileError {
        let g = self.g;
        let behind = self.p;
        if !self.telling || !(4..X0).contains(&behind) || mods(is) == 0 || self.der(is).0 != REF {
            return error;
        }
        let word = behind - 3;
        let is_clone = g.tok(behind - 1).kind() == k::RP
            && g.tok(behind - 2).kind() == k::LP
            && g.tok(word).kind() == k::IDENT
            && g.name(g.tok(word).payload()) == "clone"
            && g.tok(word - 1) == k::DOT;
        let receiver = self
            .calls_told
            .iter()
            .rev()
            .find(|known| known.name == word)
            .map(|known| known.on);
        let is_same = |ty: Ty| self.norm(ty, false) == is;
        // The rest of a struct is compared with it otherwise, and nothing is said of that.
        let is_rest = || matches!(g.tok(spans::primary_start(g, word - 1) - 1), k::DOT2);
        if !is_clone || self.norm(self.der(is).1, false) != want || !receiver.is_some_and(is_same) || is_rest() {
            return error;
        }
        let (of, found) = (self.tn(want), self.tn(is));
        let place = Labelled {
            tok: spans::primary_start(g, word - 1),
            extent: Extent::UpTo(word - 1),
            label: String::new(),
        };
        let text = format!("`{of}` does not implement `Clone`, so `{found}` was cloned instead");
        let error = error.remark(note(text, vec![place]));
        if self.is_type_param(want) {
            return match crate::helps::restricting(g, word, &of, "Clone", "Clone") {
                Some(remark) => error.remark(remark),
                None => error,
            };
        }
        let adt = self.adt_of(want).map(|a| &g.adts[a]);
        match adt.filter(|adt| g.own(adt.tok) && !g.is_implemented(CLONE, adt)) {
            Some(adt) => {
                let edit = Edit::before(attr::head_of(g, adt.tok - 1), "#[derive(Clone)]\n");
                let text = format!("consider annotating `{of}` with `#[derive(Clone)]`");
                error.remark(help(text, vec![edit], Applicability::MaybeIncorrect))
            }
            None => error,
        }
    }
}
