//! What a constant or a `const fn` may not do: call what is not `const` (E0015) or not yet (E0658). rustc:
//! `check_consts`.
use super::*;

/// Where, the number of the error, and its words.
type Wrong = (u32, Option<u16>, String);

impl Fx<'_> {
    /// All that `code` calls and may not. `place`: that of a token of the body. Its closures are not `const` themselves, but nobody can call them here.
    pub(super) fn not_const(&self, code: &lc::Code, place: impl Fn(u32) -> u32) -> Vec<Wrong> {
        // Whether these are right hangs on `[const]` bounds, which nobody reads yet.
        if self.g.feat(Feature::ConstTraitImpl) {
            return vec![];
        }
        let bodies = code.fns.iter().filter(|f| f.closure.is_none());
        let calls = bodies.flat_map(|f| f.insts.iter().zip(&f.at));
        let mut wrong: Vec<Wrong> = calls.filter_map(|(inst, at)| self.not_const_here(code, inst, place(*at))).collect();
        wrong.sort();
        wrong.dedup();
        wrong
    }
    fn not_const_here(&self, code: &lc::Code, inst: &lc::Inst, at: u32) -> Option<Wrong> {
        let place = if self.cur.is_some() {
            "constant functions"
        } else {
            "constants"
        };
        let no = |what: &str| Some((at, Some(15), format!("cannot call {what} in {place}")));
        match inst.op {
            lc::Op::Format if inst.n > 0 => no("non-const formatting macro"),
            lc::Op::Call => match code.callees[inst.b as usize] {
                // rustc has no number for it.
                lc::Callee::Value => Some((at, None, format!("function pointer calls are not allowed in {place}"))),
                lc::Callee::Closure { .. } => no("non-const closure"),
                lc::Callee::Fn { id, .. } => {
                    let FnRow::Fn(f) = self.g.fn_row(id) else { return None };
                    let fun = &self.g.fns[f];
                    let name = self.g.name(fun.name);
                    if fun.konst && fun.home.is_own() {
                        let is_new = f < self.g.base.fns && self.is_new_as_const(f);
                        return is_new.then(|| (at, Some(658), format!("`{name}` is not yet stable as a const fn")));
                    }
                    let kind = match fun.home.get() {
                        Home::Own if fun.self_ty == Ty::NONE => "function",
                        Home::Own if !fun.has_self => "associated function",
                        _ => "method",
                    };
                    no(&format!("non-const {kind} `{name}`"))
                }
            },
            _ => None,
        }
    }
    /// Is this fn of the library `const` only for crates that name a feature, which this one doesn't?
    #[cold]
    fn is_new_as_const(&self, f: FnId) -> bool {
        let g = self.g;
        let attribute = |name| crate::stability::fn_attr(g, f, name);
        let feature = attribute("rustc_const_unstable").and_then(|at| crate::stability::feature_named(g, at));
        let Some(token) = feature.and_then(|token| G::text_token(crate::door::tokens::literal(token))) else {
            return false;
        };
        let name = crate::lex::str_bytes(g.lit(token.payload()), 0);
        !std::str::from_utf8(&name).is_ok_and(|name| g.feature(name))
    }
}
