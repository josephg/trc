//! Whether the types in declarations meet the bounds of what they are made of: `struct A<T>(B<T>);` needs all that `B`
//! demands of `T`. rustc has this in `wfcheck.rs`.
use super::declared::Reader;
use super::judge::Judge;
use super::*;

impl Judge<'_> {
    /// The bounds of an item, for what they are made of.
    fn clauses_formed(&mut self, own: &[Term], at: u32) {
        let g = self.g;
        let w = &g.answers().terms;
        for clause in own {
            let goal = g.as_written(*clause).erased;
            let inside = self.asker.terms.inside_for(goal);
            let parts = self.asker.terms.children(inside).to_vec();
            if let Kind::Trait(tr) = w.kind(inside) {
                let row = si::Items::trait_(g, tr).expect("each has a row");
                // Those that are said of `Self` alone come with the bound.
                for asked in row.clauses.iter().filter(|asked| !row.supers.contains(asked)) {
                    if inside == goal {
                        let asked = self.asker.instantiate(*asked, &parts);
                        self.demand(asked, at);
                    }
                }
            }
            if inside == goal {
                parts.iter().for_each(|part| self.demand_formed(*part, at));
            }
        }
    }
    /// The type at `at` must have a size.
    fn demand_sized(&mut self, ty: Term, at: u32) {
        let goal = self.g.is_sized(ty);
        self.demand(goal.expect("the trait `Sized`").erased, at);
    }
    pub fn type_formed(&mut self, a: AdtId) {
        let g = self.g;
        let x = &g.adts[a];
        self.look(x.tok, |judge| {
            let (header, fields) = g.header_of_type(a);
            let mut said = g.schemes(&header.clauses);
            g.sized_params(&header.kinds, g.relaxed_type(a), &mut said);
            judge.assume(&header.kinds, said);
            judge.clauses_formed(&header.clauses, x.tok);
            let last = fields.len().wrapping_sub(1);
            for (i, (ty, row)) in fields.iter().zip(g.fields.slice(x.f0, x.nf as usize)).enumerate() {
                let ty = g.as_written(*ty).erased;
                judge.demand_formed(ty, row.tok);
                let may_lack_size = i == last && !x.is_enum() && x.repr & crate::attr::UNION == 0;
                if !may_lack_size {
                    judge.demand_sized(ty, row.tok);
                }
            }
        });
    }
    /// The signature of a fn, which stands in a trait, an impl or neither.
    pub fn fn_formed(&mut self, f: FnId) {
        let g = self.g;
        let fun = &g.fns[f];
        if !g.has_text(f) {
            return;
        }
        self.look(fun.sig, |judge| {
            let read = g.signature_of_fn(f);
            let mut said = g.schemes(&read.header.clauses);
            if let Some((_, goal)) = fun.of_trait().and_then(|tr| g.header_of_trait(tr).of) {
                said.push(g.as_written(goal));
            }
            g.sized_params(&read.header.kinds, g.relaxed_params(f), &mut said);
            judge.assume(&read.header.kinds, said);
            let around = match (fun.of_trait(), fun.imp.get()) {
                (Some(tr), _) => &g.header_of_trait(tr).clauses[..],
                (None, Some(id)) => &g.header_of_impl(id).clauses[..],
                (None, None) => &[],
            };
            let own: Vec<Term> =
                read.header.clauses.iter().filter(|clause| !around.contains(clause)).copied().collect();
            judge.clauses_formed(&own, fun.sig - 1);
            for (i, ty) in judge.parts_of_pointer(read.pointer).into_iter().enumerate() {
                // An `impl Trait` in a trait is looked at where an impl gives it.
                if judge.has_unnamed(ty) {
                    continue;
                }
                judge.demand_formed(ty, crate::spans::sig_type(g, fun.sig, i as u32));
            }
        });
    }
    /// The header of an impl.
    pub fn impl_formed(&mut self, im: &Impl) {
        let g = self.g;
        let Some(id) = im.written.get() else { return };
        self.look(im.ty_tok, |judge| {
            let header = g.header_of_impl(id);
            let me = header.me.expect("an impl is for a type");
            let mut said = g.schemes(&header.clauses);
            for (n, _) in (0..).zip(&header.kinds).filter(|(_, kind)| **kind == ParamKind::Type) {
                let param = g.answers().terms.make(Kind::Param(n), &[]);
                if !header.relaxed.contains(&param) {
                    said.extend(g.is_sized(param));
                }
            }
            judge.assume(&header.kinds, said);
            judge.clauses_formed(&header.clauses, im.ty_tok);
            let parts = match header.of {
                Some((_, goal)) => g.answers().terms.children(goal).to_vec(),
                None => vec![me],
            };
            for (i, part) in parts.into_iter().enumerate() {
                let at = if i == 0 && im.for_tok != 0 { im.for_tok + 1 } else { im.ty_tok };
                judge.demand_formed(g.as_written(part).erased, at);
            }
        });
    }
    pub fn trait_formed(&mut self, tr: TraitId) {
        let g = self.g;
        let x = &g.traits[tr];
        self.look(x.tok, |judge| {
            let header = g.header_of_trait(tr);
            let row = si::Items::trait_(g, ids::TraitId(tr.bits())).expect("each has a row");
            let mut said = row.clauses.clone();
            said.push(g.as_written(header.of.expect("a trait has one").1));
            judge.assume(&header.kinds, said);
            judge.clauses_formed(&header.clauses, x.tok);
        });
    }
    /// The type of a constant or static.
    pub fn const_formed(&mut self, c: ConstId) {
        let g = self.g;
        let x = &g.consts[c];
        self.look(x.tok, |judge| {
            let mut reader = Reader::new(g);
            let header = declared::read_or_fail(reader.around_const(c));
            let mut said = g.schemes(&header.clauses);
            if x.home.as_trait().is_some() {
                said.extend(header.of.map(|of| g.as_written(of.1)));
            } else {
                g.sized_params(&header.kinds, 0, &mut said);
            }
            judge.assume(&header.kinds, said);
            let ty = declared::read_or_fail(reader.type_at(&header, x.module, x.tok + 1));
            judge.demand_formed(g.as_written(ty).erased, x.tok + 1);
        });
    }
}

impl G {
    /// All that the crate declares, looked at by the rules of `fits.rs` and of this file.
    pub fn wrong_declarations(&self) -> Vec<CompileError> {
        let mut judge = judge::Judge::new(self);
        self.own_adts().for_each(|a| judge.type_formed(a));
        (self.base.traits.max(NBT).row()..self.traits.len()).for_each(|tr| judge.trait_formed(TraitId::new(tr)));
        self.impls.all().iter().for_each(|im| judge.impl_formed(im));
        self.own_timpls().for_each(|id| judge.impl_fits(id));
        (self.base.fns.max(NBF).row()..self.fns.len()).for_each(|f| judge.fn_formed(FnId::new(f)));
        for c in (self.base.consts.row()..self.consts.len()).map(ConstId::new) {
            let x = &self.consts[c];
            if x.tok != 0 && !x.is_promoted() && self.tok(x.tok) == k::COLON {
                judge.const_formed(c)
            }
        }
        judge.wrong
    }
}
