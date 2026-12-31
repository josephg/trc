//! The closures of a body as rows of the compiler, before their instructions are written.
use super::*;
use crate::door::erased::Eraser;

impl Asked<'_, '_> {
    /// Gives each closure of `code` its row and its type.
    pub(super) fn add_closures(&mut self, code: &lc::Code) -> Asks<()> {
        self.by_number = vec![t::UNIT];
        self.flags = vec![self.fx.b.lib];
        if code.fns.len() == 1 {
            return Ok(());
        }
        let g = self.fx.g;
        let after = self.fx.p;
        let tok = |n: usize| code.fns[n].at.first().copied().unwrap_or(after);
        let mut rows = vec![];
        for (n, closure) in code.fns.iter().enumerate().skip(1) {
            if closure.is_constant {
                self.flags.push(self.fx.b.lib);
                rows.push(None);
                continue;
            }
            // Not by the place of an instruction: what a macro wrote has that of its call there.
            let flags = self.flags_of_closure(closure.begins);
            self.flags.push(flags);
            let row = Clo::unread(g.srcpos(tok(n)), false);
            if closure.coroutine.is_some() {
                // That it is no closure is asked while the body is written.
                row.kind.set(kind_of_coroutine(closure))
            }
            let id = g.new_clo(row);
            rows.push(Some(id));
            self.types.closures.insert(closure.closure.ok_or(Refused::NoSuchValue)?, id);
        }
        // The type of one names those within it, so all have their rows by now.
        let mut own_types = Eraser::new(g);
        own_types.closures = self.types.closures.clone();
        for (n, closure) in code.fns.iter().enumerate().skip(1) {
            let Some(ty) = closure.ty.filter(|_| rows[n - 1].is_some()) else {
                self.by_number.push(t::UNIT);
                continue;
            };
            let own = own_types.of(ty, &mut |ty| ty).map_err(|_| Refused::Type)?;
            g.clos[rows[n - 1].expect("it was just seen")].ty.set(own);
            let ty = self.type_of(ty)?;
            self.by_number.push(ty);
        }
        for (n, outer) in code.fns.iter().enumerate().skip(1) {
            for inner in outer.insts.iter().filter(|i| i.op == lc::Op::Closure) {
                let inner = rows[inner.a as usize - 1].ok_or(Refused::NoSuchValue)?;
                g.clos[inner].up.set(rows[n - 1]);
            }
        }
        for (n, closure) in code.fns.iter().enumerate().skip(1) {
            if let (Some(whole), Some(id)) = (closure.whole, rows[n - 1]) {
                g.clos[id].whole.set(rows[whole.closure.index() - 1])
            }
        }
        for (n, closure) in code.fns.iter().enumerate().skip(1) {
            let Some(id) = rows[n - 1] else { continue };
            let mut real = vec![];
            for capture in &closure.captures {
                let ty = self.type_at(code, capture.place)?;
                real.push(match capture.by {
                    lc::By::Ref => g.ptr_to(ty, REF),
                    lc::By::Mut => g.ptr_to(ty, MUTREF),
                    lc::By::Move => ty,
                });
            }
            let mut signature = vec![];
            for term in &closure.signature {
                signature.push(self.type_of(*term)?);
            }
            let mut ret = signature.pop().ok_or(Refused::NoSuchValue)?;
            let mut params = self.listed(signature);
            self.captures.insert(self.by_number[n], real.clone());
            if closure.coroutine.is_some() {
                // `Clo::ret` is what it comes to, not what each call gives.
                let parts = |ty| match g.itself(ty) {
                    Some(Tk::App(_, args)) => Ok(g.list(args)),
                    _ => Err(Refused::Type),
                };
                let kind = kind_of_coroutine(closure);
                ret = match (kind, parts(ret)?) {
                    (CloKind::AsyncGen, [next]) => parts(*next)?[0],
                    // What it yields, and what it comes to.
                    (_, [yields, returns]) => g.intern_tuple(&[*yields, *returns]),
                    (_, args) => args[0],
                };
                params = if kind.is_coroutine() {
                    let takes = g.tuple_of(params).first().copied().ok_or(Refused::Type)?;
                    g.intern_tuple(&[t::UNIT, takes])
                } else {
                    t::UNIT
                };
                g.clos[id].params.set(params);
                g.clos[id].st.set(real.len() as u32);
                // The body names `<F as Future>::Output` within other types.
                g.clos[id].ret.set(ret);
                real.push(t::unsigned(derust_lower::number_kind(closure.rests.len()).into()));
            }
            self.fx.pclos.push(clo::PClo {
                id,
                kind: match (closure.coroutine, closure.kind) {
                    (Some(_), _) => kind_of_coroutine(closure),
                    (None, Some(lc::ClosureKind::Fn)) => CloKind::Fn,
                    (None, Some(lc::ClosureKind::FnMut)) => CloKind::FnMut,
                    _ => CloKind::FnOnce,
                },
                params,
                ret,
                caps: real.clone(),
                real,
                tok: tok(n),
                at: vec![],
                lends: closure.whole.is_some_and(|whole| whole.lends),
                body: Body::default(),
                why: [(NONE, 0); 2],
                once: false,
            });
        }
        for closure in &self.fx.pclos {
            // What the types around one are made of is asked while the body is written: `<Map<I, F> as Iterator>::Item`.
            // What a coroutine keeps is not known by now.
            if !closure.kind.is_block() {
                closure.tell(g)
            }
        }
        Ok(())
    }
    /// What the coroutines of `code` keep, now that this is known: `flags` more bytes each.
    pub(super) fn add_kept(&mut self, code: &lc::Code, resting: &[(derust_lower::resting::Resting, u32)]) -> Asks<()> {
        let g = self.fx.g;
        let own = code
            .fns
            .iter()
            .zip(resting)
            .enumerate()
            .skip(1)
            .filter(|(_, (f, _))| !f.is_constant);
        for (at, (_, (closure, (resting, flags)))) in own.enumerate() {
            if closure.coroutine.is_none() {
                continue;
            }
            let (mut types, mut only_in, mut terms) = (vec![], vec![], vec![]);
            for kept in &resting.kept {
                types.push(self.type_of(kept.ty)?);
                only_in.push(kept.only_in.unwrap_or(NONE));
                terms.push(kept.ty);
            }
            types.resize(types.len() + *flags as usize, t::BOOL);
            only_in.resize(types.len(), NONE);
            let row = &mut self.fx.pclos[at];
            row.caps.extend(&types);
            row.real.extend(&types);
            row.at = only_in;
            g.tell_resting(closure.closure.ok_or(Refused::NoSuchValue)?, &terms, row.tok);
        }
        Ok(())
    }
    /// Those that `Body::lib` has of a closure that begins at `at`. In the library its operators do as the program's
    /// do only if it has an attribute for that itself.
    fn flags_of_closure(&self, at: u32) -> u8 {
        use crate::pre::{DEPENDS, NOCHK};
        let fx = &*self.fx;
        if !fx.g.in_lib(fx.module) || fx.b.lib & (NOCHK | DEPENDS) == 0 {
            return fx.b.lib;
        }
        fx.b.lib & !(NOCHK | DEPENDS) | if fx.unmarked(at) { NOCHK } else { DEPENDS }
    }
    /// Tells all what is behind the opaque types of this body. Before its instructions are written, as these may hang
    /// on such types of other bodies, and those on ours.
    pub(super) fn tell_hidden(&mut self, code: &lc::Code) -> Asks<()> {
        // In a body for certain arguments it is what the generic one has said, for these.
        if self.fx.made_for.is_some() {
            return Ok(());
        }
        self.fx.hidt.clear();
        // Who reads it once more, for certain arguments, has closures of his own: the types are those of the first.
        if self.fx.made_for.is_some() {
            return Ok(());
        }
        for (id, term) in &code.hidden {
            let ty = self.type_of(*term)?;
            let it = ATyId::at(id.0);
            // Its parameters are those of the alias, and what was found names those of the fn.
            if self.fx.g.atys[it].stands != StandsBits::RESULT && self.fx.g.hasp(ty) {
                self.detail = "an alias with parameters".into();
                return Err(Refused::Type);
            }
            self.fx.hidt.push((it, ty));
        }
        self.fx.g.tell_hidden(&code.hidden, &self.params);
        self.fx.publish();
        Ok(())
    }
    fn listed(&self, types: Vec<Ty>) -> Ty {
        if types.is_empty() {
            t::UNIT
        } else {
            self.fx.g.intern_tuple(&types)
        }
    }
    /// The type of the place that a closure captures.
    fn type_at(&mut self, code: &lc::Code, place: lc::PlaceId) -> Asks<Ty> {
        let place = code.places[place.index()];
        let mut ty = self.type_of(code.locals[place.local.index()].ty)?;
        for part in &code.projs[place.from as usize..][..place.len as usize] {
            let g = self.fx.g;
            ty = match (*part, g.itself(ty)) {
                (lc::Proj::Deref, _) => back(self.inner(out(ty))?),
                (lc::Proj::Index(_) | lc::Proj::At { .. }, Some(Tk::Array(of, _) | Tk::Slice(of))) => of,
                (lc::Proj::Sub { from, to }, Some(Tk::Array(of, n))) => {
                    g.array_of(of, Len::of(n.or_many() - from - to))
                }
                (lc::Proj::Sub { .. }, _) => ty,
                (lc::Proj::Field { variant, field }, _) => {
                    let mut fields = vec![];
                    self.fields(out(ty), variant, &mut fields)?;
                    back(fields.get(field as usize).ok_or(Refused::NoSuchPart)?.ty)
                }
                _ => return Err(Refused::NoSuchPart),
            };
        }
        Ok(ty)
    }
}
fn kind_of_coroutine(of: &lc::FnCode) -> CloKind {
    match of.coroutine.map(|of| (of.kind, of.is_movable)) {
        Some((CoroutineKind::Gen, _)) => CloKind::Gen,
        Some((CoroutineKind::AsyncGen, _)) => CloKind::AsyncGen,
        Some((CoroutineKind::Coroutine, true)) => CloKind::Coroutine,
        Some((CoroutineKind::Coroutine, false)) => CloKind::StaticCoroutine,
        Some((CoroutineKind::Async, _)) | None => CloKind::Async,
    }
}
