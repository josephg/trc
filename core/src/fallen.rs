//! `never_type_fallback_flowing_into_unsafe`: a value that is never there, as that of `return`, has no type that the
//! program tells, and becomes `!`. In older editions it was `()`. What an `unsafe` operation does may depend on that:
//! `unsafe { mem::zeroed() }` made a `()` and would make a `!` now.
use super::*;
use crate::lint::l;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Call,
    /// A fn that is named and not called there.
    Named,
    Deref,
    Union,
}

/// An operation that needs `unsafe`, at `tok`, and a type that decides what it does.
pub struct Risk {
    tok: u32,
    kind: Kind,
    ty: Ty,
}

impl Fx<'_> {
    /// Notes an operation, if somebody asks for them.
    #[cold]
    pub(super) fn note_risk(&mut self, tok: u32, kind: Kind, ty: Ty) {
        if let Some(facts) = self.lnt.as_mut().filter(|_| ty & LOCAL != 0) {
            facts.risks.push(Risk { tok, kind, ty });
        }
    }
    /// At the end of the body: what is still open of the types of values that are never there is `!`.
    #[cold]
    pub(super) fn fall_to_never(&mut self) {
        let open: Vec<Ty> = std::mem::take(&mut self.divs).into_iter().filter(|t| self.is_var(*t)).collect();
        if open.is_empty() {
            return;
        }
        self.look_at_risks(&open);
        for ty in open {
            if self.is_var(ty) {
                self.unify(ty, t::NEVER);
            }
        }
    }
    fn look_at_risks(&mut self, open: &[Ty]) {
        let g = self.g;
        if self.cur.is_none_or(|f| f < g.base.fns) || self.trial {
            return;
        }
        if let Some(facts) = &self.lnt {
            let mut told = vec![];
            for risk in &facts.risks {
                if open.iter().any(|var| self.occurs(self.sh(*var), risk.ty)) && !told.contains(&risk.tok) {
                    told.push(risk.tok);
                    g.lint
                        .note(g, self.start_of_risk(risk), l::never_type_fallback_flowing_into_unsafe, text(g, risk));
                }
            }
            return;
        }
        // Nothing of this has been noted. That such a type stays open is rare, and `unsafe` in the same body more so.
        let body = g.fns[self.cur.unwrap()].body();
        let has_unsafe = |body: u32| (body..body + g.tok(body).payload()).any(|q| g.tok(q) == kw(s::UNSAFE));
        if self.watching || body == 0 || !(g.fns[self.cur.unwrap()].unsaf || has_unsafe(body)) {
            return;
        }
        let (f, mut fx) = (self.cur.unwrap(), Fx::new(g));
        fx.watching = true;
        let _ = guard(|| fx.read_body(f));
    }
    fn start_of_risk(&self, risk: &Risk) -> u32 {
        match risk.kind {
            Kind::Deref => risk.tok,
            _ => crate::attr::start_of(self.g, risk.tok + 1),
        }
    }
}

fn text(g: &G, risk: &Risk) -> String {
    let what = match risk.kind {
        Kind::Call if crate::recover::is_method(g, risk.tok) => "call to an `unsafe` method",
        Kind::Call => "call to an `unsafe` function",
        Kind::Named => "`unsafe` function",
        Kind::Deref => "raw pointer dereference",
        Kind::Union => "union access",
    };
    format!("never type fallback affects this {what}")
}
