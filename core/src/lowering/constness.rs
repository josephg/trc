//! What a constant or a `const fn` may not do: call what is not `const` (E0015) or not yet (E0658), and drop what has
//! a destructor that is not (E0493). rustc: `check_consts`.
use super::*;

/// Where, the number of the error, and its words.
type Wrong = (u32, Option<u16>, String);

impl Fx<'_> {
    /// All that `code` calls and may not. `place`: that of a token of the body. Its closures are not `const` themselves, but nobody can call them here.
    pub(super) fn not_const(&mut self, code: &lc::Code, place: impl Fn(u32) -> u32) -> Vec<Wrong> {
        // Whether these are right hangs on `[const]` bounds, which nobody reads yet.
        if self.g.feat(Feature::ConstTraitImpl) {
            return vec![];
        }
        let mut wrong = self.not_dropped(code, &place);
        let bodies = code.fns.iter().filter(|f| f.closure.is_none());
        let calls = bodies.flat_map(|f| f.insts.iter().zip(&f.at));
        wrong.extend(calls.filter_map(|(inst, at)| self.not_const_here(code, inst, place(*at))));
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
    /// What `code` drops on its way, a panic aside. What was moved away surely is no matter.
    fn not_dropped(&mut self, code: &lc::Code, place: &impl Fn(u32) -> u32) -> Vec<Wrong> {
        let mut wrong = vec![];
        let mut types = crate::door::types::Types::new(self.g);
        for f in code.fns.iter().filter(|f| f.closure.is_none()) {
            for (inst, at) in f.insts.iter().zip(&f.at) {
                let (mut next, count) = match inst.op {
                    lc::Op::Return => (lc::chain_of(inst.b), usize::MAX),
                    lc::Op::Exit => (lc::chain_of(inst.a), inst.n as usize),
                    lc::Op::Drop if inst.flags != lc::DropState::Empty as u8 => {
                        wrong.extend(self.not_dropped_here(code, f, lc::PlaceId(inst.a), place(*at), &mut types));
                        continue;
                    }
                    _ => continue,
                };
                for _ in 0..count {
                    let Some(id) = next else { break };
                    let node = f.drops[id.index()];
                    if node.state != lc::DropState::Empty {
                        wrong.extend(self.not_dropped_here(code, f, node.place, place(*at), &mut types));
                    }
                    next = node.next;
                }
            }
        }
        wrong
    }
    fn not_dropped_here(
        &mut self,
        code: &lc::Code,
        f: &lc::FnCode,
        dropped: lc::PlaceId,
        at: u32,
        types: &mut crate::door::types::Types,
    ) -> Option<Wrong> {
        let place = code.places[dropped.index()];
        // A part is only dropped alone if something else was moved out, or a new value takes its place.
        if place.len > 0 {
            return None;
        }
        let local = &code.locals[place.local.index()];
        let ty = types.of(local.ty, &mut |ty| self.with_items(ty)).ok()?;
        let is_put = |inst: &&lc::Inst| {
            inst.op == lc::Op::Store && {
                let to = code.places[inst.a as usize];
                to.local == place.local && to.len == 0
            }
        };
        let mut puts = f.insts.iter().filter(is_put).peekable();
        // A parameter, or what comes together at a join, may be anything.
        let may_hold = puts.peek().is_none() || puts.any(|put| self.may_drop(code, f, lc::Operand::of_bits(put.b)));
        if self.const_drop(ty) || !may_hold {
            return None;
        }
        let at = if local.at == 0 { at } else { local.at };
        let ty = self.g.tyname(ty);
        Some((at, Some(493), format!("destructor of `{ty}` cannot be evaluated at compile-time")))
    }
    /// May this value have something to drop? `None` has not, whatever its type is.
    fn may_drop(&self, code: &lc::Code, f: &lc::FnCode, value: lc::Operand) -> bool {
        match value.view() {
            lc::View::Const(at) => self.constant_may_drop(code, at),
            lc::View::Value(inst) if value != lc::Operand::NOTHING => {
                let inst = f.insts[inst.index()];
                let parts = || &code.lists[inst.a as usize..][..inst.b as usize];
                inst.op != lc::Op::Make || self.has_own_drop(inst.ty) || parts().iter().any(|part| self.may_drop(code, f, *part))
            }
            _ => true,
        }
    }
    fn constant_may_drop(&self, code: &lc::Code, at: lc::ConstIx) -> bool {
        let (ty, value) = &code.consts[at.index()];
        if matches!(value, lc::Const::Tree { .. } | lc::Const::Empty) && self.has_own_drop(*ty) {
            return true;
        }
        match value {
            lc::Const::Tree { parts, .. } => parts.iter().any(|part| self.constant_may_drop(code, *part)),
            lc::Const::Item(id, _) => self.g.consts[ConstId::at(id.0)].holds.peek().has(Holds::DROP),
            lc::Const::Empty | lc::Const::Int(_) | lc::Const::Float(_) | lc::Const::Str(_) | lc::Const::Ref(_) => false,
            _ => true,
        }
    }
    /// Has the type an impl of `Drop`, whatever is in it?
    fn has_own_drop(&self, ty: Term) -> bool {
        match derust_traits::items::Items::terms(self.g).kind(ty) {
            derust_traits::term::Kind::Adt(id) => self.g.adts[AdtId::at(id.0)].drop.is_some(),
            _ => false,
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
