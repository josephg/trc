//! What a constant or a `const fn` may not do: call what is not `const` (E0015) or not yet (E0658), and drop what has
//! a destructor that is not (E0493). rustc: `check_consts`.
use super::*;

/// Where, the number of the error, and its words.
type Wrong = (u32, Option<u16>, String);

impl Fx<'_> {
    /// All that `code` calls and may not. `place`: that of a token of the body. Its closures are not `const`
    /// themselves, but nobody can call them here.
    pub(super) fn not_const(
        &mut self,
        code: &lc::Code,
        (params, env): (&[ParamKind], derust_traits::ids::EnvId),
        place: impl Fn(u32) -> u32,
    ) -> Vec<Wrong> {
        let bodies = code.fns.iter().filter(|f| f.closure.is_none());
        let insts = bodies.flat_map(|f| f.insts.iter().zip(&f.at));
        let of_pointers = |(inst, at): (&lc::Inst, &u32)| Some((place(*at), None, Self::not_of_pointers(inst)?.into()));
        let mut wrong: Vec<Wrong> = insts.clone().filter_map(of_pointers).collect();
        // Whether the others are right hangs on `[const]` bounds, which nobody reads yet.
        if !self.g.feat(Feature::ConstTraitImpl) {
            wrong.extend(insts.filter_map(|(inst, at)| self.not_const_here(code, inst, place(*at))));
            if !self.g.feature("const_precise_live_drops") {
                wrong.extend(self.not_dropped(code, (params, env), &place));
            }
        }
        wrong.sort();
        wrong.dedup();
        wrong
    }
    /// The address of a pointer is known only when the program runs.
    fn not_of_pointers(inst: &lc::Inst) -> Option<&'static str> {
        match inst.op {
            lc::Op::Cast if inst.flags == lc::Inst::OF_ADDRESS => {
                Some("pointers cannot be cast to integers during const eval")
            }
            lc::Op::Bin if inst.n == lc::Inst::OF_ADDRESSES => {
                Some("pointers cannot be reliably compared during const eval")
            }
            _ => None,
        }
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
            lc::Op::Closure if code.fns[inst.a as usize].coroutine.is_some() => {
                let may = self.g.feature("const_async_blocks");
                (!may).then(|| (at, Some(658), format!("`async` blocks are not allowed in {place}")))
            }
            lc::Op::Call if inst.flags == lc::Inst::OF_PATTERN => {
                let lc::Callee::Fn { args, .. } = code.callees[inst.b as usize] else {
                    return None;
                };
                let terms = derust_traits::items::Items::terms(self.g);
                let is_text = |ty: &Term| {
                    let text = derust_traits::term::Kind::Primitive(derust_traits::term::Primitive::Str);
                    terms.kind(*ty) == text
                };
                // rustc goes through the elements of all others.
                let is_text = code.types(args).first().is_some_and(is_text) && !self.g.feature("const_cmp");
                is_text.then(|| (at, Some(658), format!("cannot match on `str` in {place}")))
            }
            lc::Op::Call => match code.callees[inst.b as usize] {
                // rustc has no number for it.
                lc::Callee::Value => Some((at, None, format!("function pointer calls are not allowed in {place}"))),
                lc::Callee::Closure { .. } => no("non-const closure"),
                lc::Callee::Fn { id, .. } => {
                    let FnRow::Fn(f) = self.g.fn_row(id) else { return None };
                    let fun = &self.g.fns[f];
                    // An intrinsic is what the compiler makes of it.
                    if self.g.intrm.peek().is_some_and(|m| m == fun.module) {
                        return None;
                    }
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
    /// What `code` drops on its way, a panic aside, though it may have a destructor.
    fn not_dropped(
        &mut self,
        code: &lc::Code,
        (params, env): (&[ParamKind], derust_traits::ids::EnvId),
        place: &impl Fn(u32) -> u32,
    ) -> Vec<Wrong> {
        let mut found = vec![];
        let mut types = crate::door::types::Types::new(self.g, params);
        let may_type_drop = |ty| {
            let ty = crate::door::types::Types::new(self.g, params).of(ty, &mut |ty| self.g.settled(ty));
            ty.map_or(true, |ty| !self.const_drop(ty, &|ty| self.g.is_copy_in(ty, params, env)))
        };
        for f in code.fns.iter().filter(|f| f.closure.is_none()) {
            // Most drop nothing.
            if !f.drops.is_empty() || f.insts.iter().any(|inst| inst.op == lc::Op::Drop) {
                let has_own_drop = |ty| self.has_own_drop(ty);
                let constant_drops =
                    |id: derust_body::items::ConstId| self.g.consts[ConstId::at(id.0)].holds.peek().has(Holds::DROP);
                let held = destructors::Held { code, f, has_own_drop: &has_own_drop, may_type_drop: &may_type_drop, constant_drops: &constant_drops };
                found.extend(
                    held.dropped()
                        .into_iter()
                        .map(|(local, inst)| (local, place(f.at[inst as usize]))),
                );
            }
        }
        let mut wrong = vec![];
        for (local, at) in found {
            let local = &code.locals[local.index()];
            let Ok(ty) = types.of(local.ty, &mut |ty| self.with_items(ty)) else {
                continue;
            };
            if !self.const_drop(ty, &|ty| self.g.is_copy_in(ty, params, env)) {
                let at = if local.at == 0 { at } else { local.at };
                let ty = self.g.tyname(ty);
                wrong.push((at, Some(493), format!("destructor of `{ty}` cannot be evaluated at compile-time")));
            }
        }
        wrong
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
