//! Whether an impl gives what its trait declares: the bounds of the trait hold, its fns can be called as the trait says,
//! its types meet what is asked of them, and its constants have the right type. rustc has this in
//! `compare_impl_item.rs`.
use super::declared::{Reader, Signature};
use super::judge::Judge;
use super::*;
use crate::lex::Token as _;
use derust_traits::term::VarKind;

/// One impl of a trait, for its own parameters.
struct OfImpl {
    id: TImplId,
    kinds: Box<[ParamKind]>,
    /// Its bounds.
    said: Vec<Scheme>,
    /// What the trait gets, `Self` first.
    args: Vec<Term>,
}

/// How many parameters of each kind a list has.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Counts {
    lifetimes: usize,
    types: usize,
    consts: usize,
}
impl Counts {
    /// `unnamed` of the types are `impl Trait`.
    fn of(kinds: &[ParamKind], unnamed: u32) -> Counts {
        let count = |wanted| kinds.iter().filter(|kind| **kind == wanted).count();
        Counts {
            lifetimes: count(ParamKind::Lifetime),
            types: count(ParamKind::Type) - unnamed as usize,
            consts: count(ParamKind::Const),
        }
    }
}

impl Judge<'_> {
    pub fn impl_fits(&mut self, id: TImplId) {
        let g = self.g;
        let im = &g.timpls[id];
        // What `#[derive]` makes fits.
        if im.neg || im.written.get().is_none() {
            return;
        }
        let (kinds, head, said) = g.said_by_impl(id);
        let args = g.terms.children(head.erased).to_vec();
        let own = OfImpl { id, kinds, said, args };
        self.assume(&own.kinds, own.said.clone());
        self.look(im.tok, |judge| judge.trait_allows(&own));
        if let Some(written) = im.written.get().filter(|_| g.traits[im.tr].nt != 0) {
            let x = g.impl_at(written);
            let header = g.header_of_impl(written);
            let list = (x.lt | x.gt) & !GC;
            if list != 0 {
                self.look(list, |judge| {
                    let names = g.traits[im.tr].t0.run(g.traits[im.tr].nt).map(|it| g.atys[it].name);
                    let values = names.filter(|name| *name != s::IMPL).filter_map(|name| g.value_in_impl(written, name));
                    let values: Vec<Term> = values.map(|value| value.written).collect();
                    judge.lifetimes_constrained(header, &values, list)
                });
            }
        }
        let t = g.traits[im.tr];
        let given = |k: u32| g.iitems[(im.items + k) as usize];
        for k in 0..t.nt {
            if let (Some(_), it) = (given(t.nf + t.nc + k).is_some().then_some(()), t.t0.nth(k)) {
                if g.atys[it].name != s::IMPL {
                    self.look(im.tok, |judge| judge.type_fits(&own, it));
                }
            }
        }
        for k in 0..t.nc {
            if given(t.nf + k).is_some() {
                let c = ConstId::of(given(t.nf + k).def());
                self.look(im.tok, |judge| judge.const_fits(&own, t.c0.nth(k), c));
            }
        }
        for k in 0..t.nf {
            if given(k).is_some() {
                let f = FnId::of(given(k).def());
                if g.has_text(f) && g.has_text(t.f0.nth(k)) {
                    self.look(g.fns[f].sig, |judge| judge.fn_fits(&own, t.f0.nth(k), f));
                }
            }
        }
    }
    /// What the trait demands of its `Self` and arguments, supertraits among it.
    fn trait_allows(&mut self, own: &OfImpl) {
        let g = self.g;
        let im = &g.timpls[own.id];
        let row = si::Items::trait_(g, ids::TraitId(im.tr.bits())).expect("each has a row");
        // Also what stands above those above: bounds of impls may take that from each other, and nobody has it.
        for clause in &g.all_said_by(row.clauses.clone()).all {
            let goal = self.asker.instantiate(*clause, &own.args);
            if let Some(failure) = self.fails(goal) {
                let is_of_self = g.subject(clause.erased) == g.terms.make(Kind::Param(0), &[]);
                let at = if is_of_self { crate::spans::self_type(g, im.tok) } else { im.tok };
                let error = self.unmet(goal, failure, at);
                self.tell(error);
            }
        }
    }
    /// The arguments of an item of the trait, as an item of the impl with the parameters `kinds` has them: those of the
    /// trait, then the item's own.
    fn args_of_item(&mut self, own: &OfImpl, of_trait: &[ParamKind], kinds: &[ParamKind]) -> Vec<Term> {
        let w = &self.g.terms;
        let mut args = own.args.clone();
        let first = own.kinds.len();
        let numbers = |wanted: bool| {
            let own = (first as u32..).zip(&kinds[first..]);
            own.filter(move |(_, kind)| (**kind == ParamKind::Lifetime) == wanted).map(|(n, _)| n)
        };
        let mut others = numbers(false);
        for kind in &of_trait[own.args.len()..] {
            args.push(match kind {
                ParamKind::Lifetime => w.erased(),
                _ => w.make(Kind::Param(others.next().expect("they have been counted")), &[]),
            });
        }
        args
    }
    /// The same with their lifetimes: `header` is that of the impl.
    fn written_args_of_item(
        &self,
        header: &declared::Header,
        of_trait: &[ParamKind],
        kinds: &[ParamKind],
    ) -> Vec<Term> {
        let w = &self.g.terms;
        let mut args = w.children(header.of.expect("it is an impl of a trait").1).to_vec();
        let first = header.kinds.len();
        let of_kind = |is_lifetime: bool| {
            let own = (first as u32..).zip(&kinds[first..]);
            own.filter(move |(_, kind)| (**kind == ParamKind::Lifetime) == is_lifetime).map(|(n, _)| n)
        };
        let (mut lifetimes, mut others) = (of_kind(true), of_kind(false));
        for kind in &of_trait[args.len()..] {
            let own = match kind {
                ParamKind::Lifetime => lifetimes.next().map(|n| w.make(Kind::Named(n), &[])),
                _ => others.next().map(|n| w.make(Kind::Param(n), &[])),
            };
            args.extend(own)
        }
        args
    }
    /// Has the item in the impl as many parameters as that of the trait? The error is told.
    fn counts_fit(&mut self, what: (&str, u32), at: u32, own: Counts, asked: Counts) -> bool {
        if (own.types, own.consts) == (asked.types, asked.consts) {
            return true;
        }
        let (kind, name) = (what.0, self.g.name(what.1));
        let (own, asked, sort) = if own.types != asked.types {
            (own.types, asked.types, "type")
        } else {
            (own.consts, asked.consts, "const")
        };
        let text = |n: usize| format!("{n} {sort} parameter{}", if n == 1 { "" } else { "s" });
        let msg = format!("{kind} `{name}` has {} but its trait declaration has {}", text(own), text(asked));
        self.tell(CompileError::new(at, msg).with_code(49));
        false
    }
    fn lifetimes_fit(&mut self, what: (&str, u32), at: u32, own: Counts, asked: Counts) -> bool {
        if own.lifetimes == asked.lifetimes {
            return true;
        }
        let (kind, name) = (what.0, self.g.name(what.1));
        let msg = format!("lifetime parameters or bounds on {kind} `{name}` do not match the trait declaration");
        self.tell(CompileError::new(at, msg).with_code(195));
        false
    }
    /// Have the constant parameters of an item, whose lists are at these places, the types that the trait says?
    fn consts_fit(
        &mut self,
        what: (&str, u32),
        at: u32,
        (own, first): (&bi::Generics, usize),
        (asked, of_trait, tr): (&bi::Generics, usize, TraitId),
    ) -> bool {
        let g = self.g;
        let own = own.consts.iter().filter(|param| param.number as usize >= first);
        let asked = asked.consts.iter().filter(|param| param.number as usize >= of_trait);
        for (own, asked) in own.zip(asked) {
            let has_params = |ty: Term| g.terms.has(ty, derust_traits::term::Flags::PARAM);
            if own.ty != asked.ty && !has_params(own.ty) && !has_params(asked.ty) {
                let (kind, name, tr) = (what.0, g.name(what.1), g.name(g.traits[tr].name));
                let msg = format!("{kind} `{name}` has an incompatible generic parameter for trait `{tr}`");
                self.tell(CompileError::new(at, msg).with_code(53));
                return false;
            }
        }
        true
    }
    fn type_fits(&mut self, own: &OfImpl, it: ATyId) {
        let g = self.g;
        let im = &g.timpls[own.id];
        let id = ids::AssocId(it.bits());
        let row = si::Items::assoc(g, id).expect("a trait has it");
        let written = im.written.get().expect("this impl has a text");
        let Some(name_end) = g.item_in_impl(written, g.atys[it].name) else {
            return;
        };
        let list = if g.tok(name_end) == k::LT { g.skip_angles(name_end) } else { name_end };
        let sign = (list..).find(|q| matches!(g.tok(*q).kind(), k::EQ | k::SEMI | k::EOF)).unwrap_or(list);
        // Behind the `=`, which `>=` has taken in.
        let at = if g.tok(sign) == k::EQ { sign + 1 } else { list };
        let read = Reader::new(g).of_value(g.impl_at(written), name_end, g.header_of_impl(written));
        let read = declared::read_or_fail(read);
        let Some(value) = read.value else { return };
        let what = ("associated type", g.atys[it].name);
        let counts = Counts::of(&read.header.kinds[own.kinds.len()..], 0);
        let asked = Counts::of(&row.params[own.args.len()..], 0);
        if !self.counts_fit(what, name_end, counts, asked) || !self.lifetimes_fit(what, name_end, counts, asked) {
            return;
        }
        let consts_fit = |judge: &mut Self| {
            let list = if g.tok(name_end) == k::LT { name_end | GC } else { 0 };
            let of_own = g.generics_by(&read.header, g.impl_at(written).module, None, &[list]);
            let of_asked = g.generics_of_item(it, 0);
            judge.consts_fit(what, name_end, (&of_own, own.kinds.len()), (&of_asked, own.args.len(), im.tr))
        };
        if counts.consts != 0 && !consts_fit(self) {
            return;
        }
        if !read.needs.is_empty() {
            let around = g.header_of_trait(im.tr);
            let of_trait = declared::read_or_fail(Reader::new(g).of_item(it, around));
            let of_impl = g.header_of_impl(written);
            let args = self.written_args_of_item(of_impl, &of_trait.header.kinds, &read.header.kinds);
            self.lifetimes_of_type_fit(of_impl, &read.header, &of_trait.header.clauses, &args, name_end);
        }
        let args = self.args_of_item(own, &row.params, &read.header.kinds);
        // Said of its own parameters: that those of the impl have a size is known.
        let mut sized = vec![];
        g.sized_by_header(&read.header, &mut sized);
        let is_own = |of: Term| {
            matches!(g.terms.kind(of), Kind::Param(n) if n as usize >= own.kinds.len())
        };
        let sized = sized.into_iter().filter(|clause| is_own(g.subject(clause.erased)));
        let needs: Vec<Scheme> = g.schemes(&read.needs).into_iter().chain(sized).collect();
        if !(needs.is_empty() && row.clauses.is_empty()) {
            // The impl may ask for no more than the trait does, ..
            let asked: Vec<Term> = row.clauses.iter().map(|clause| self.asker.instantiate(*clause, &args)).collect();
            let with = |more: Vec<Scheme>| own.said.iter().copied().chain(more).collect::<Vec<_>>();
            self.assume(&read.header.kinds, with(asked.iter().filter(|goal| !goal.is_local()).copied().map(same).collect()));
            for need in &needs {
                if self.fails(need.erased).is_some() {
                    return self.tell(stricter(name_end - 1));
                }
            }
            // .. and has to repeat what does not hold by itself.
            self.assume(&read.header.kinds, with(needs));
            for clause in &row.clauses {
                let goal = self.asker.instantiate(*clause, &args);
                self.demand(goal, name_end - 1);
            }
        }
        // Said of the type itself, for whatever the impl gives as it: that is this value.
        let me = g.terms.make(Kind::Assoc(id), &args);
        let value = g.as_written(value).erased;
        if let Some(leak) = g.leak_of_impl(g.header_of_impl(written).of.expect("it is an impl of a trait").1, value, name_end - 1) {
            self.tell(leak)
        }
        for clause in row.bounds.iter().chain(&row.inner_bounds) {
            let goal = self.asker.instantiate(*clause, &args);
            let goal = self.asker.terms.map(goal, &mut |_, part, _| (part == me).then_some(value));
            self.demand(goal, at);
        }
        self.demand_formed(value, at);
        self.assume(&own.kinds, own.said.clone());
    }
    fn const_fits(&mut self, own: &OfImpl, asked: ConstId, c: ConstId) {
        let g = self.g;
        let (x, of_trait) = (&g.consts[c], &g.consts[asked]);
        let im = g.timpls[own.id].written.get().expect("this impl has a text");
        let mut reader = Reader::new(g);
        let ty = declared::read_or_fail(reader.type_of_const(g.header_of_impl(im), x.module, x.tok + 1));
        let around = g.header_of_trait(g.timpls[own.id].tr);
        let wanted = declared::read_or_fail(reader.type_of_const(around, of_trait.module, of_trait.tok + 1));
        let written = (ty, wanted);
        let ty = g.as_written(ty).erased;
        let wanted = self.asker.instantiate(g.as_written(wanted), &own.args);
        if !self.is_subtype(ty, wanted) {
            let msg = format!("implemented const `{}` has an incompatible type for trait", g.name(x.name));
            let error = CompileError::new(x.tok + 1, msg).with_code(326).label(self.label(wanted, ty));
            self.tell(error);
        } else {
            let header = g.header_of_impl(im);
            let args = self.written_args_of_item(header, &around.kinds, &header.kinds);
            self.lifetimes_of_const_fit(header, written.0, written.1, &args, x.tok + 1);
        }
    }
    fn label(&self, wanted: Term, is: Term) -> String {
        let mut to_ty = crate::door::erased::Eraser::new(self.g);
        let mut of = |term| to_ty.of(term, &mut |ty| ty);
        match (of(wanted), of(is)) {
            (Ok(wanted), Ok(is)) => self.g.mismatch_label(wanted, is),
            _ => format!("expected `{}`, found `{}`", self.name_of(wanted), self.name_of(is)),
        }
    }
    fn fn_fits(&mut self, own: &OfImpl, asked: FnId, f: FnId) {
        let g = self.g;
        let (fun, of_trait) = (&g.fns[f], &g.fns[asked]);
        let (is, wanted) = (g.signature_of_fn(f), g.signature_of_fn(asked));
        // Nobody can tell whether that would fit.
        let has_error = |of: &Signature| g.terms.has(of.pointer, derust_traits::term::Flags::ERROR);
        if has_error(is) || has_error(wanted) {
            return;
        }
        let kind = if fun.has_self { "method" } else { "associated function" };
        let what = (kind, fun.name);
        if !self.marks_fit(fun, of_trait) || !self.self_fits(fun, of_trait) {
            return;
        }
        let generics = crate::spans::generics_of(g, fun.sig);
        let own_kinds = &is.header.kinds[own.kinds.len()..];
        let asked_kinds = &wanted.header.kinds[own.args.len()..];
        let (counts, needed) = (Counts::of(own_kinds, is.unnamed), Counts::of(asked_kinds, wanted.unnamed));
        if is.unnamed != wanted.unnamed && counts.types + is.unnamed as usize == needed.types + wanted.unnamed as usize {
            let msg = format!(
                "method `{}` has incompatible signature for trait: the type parameters and `impl Trait` have to match",
                g.name(fun.name)
            );
            return self.tell(CompileError::new(generics, msg).with_code(643));
        }
        if !self.counts_fit(what, generics, counts, needed) || is.unnamed != wanted.unnamed {
            return;
        }
        if !self.param_count_fits(fun, of_trait) || !self.lifetimes_fit(what, generics, counts, needed) {
            return;
        }
        let (im, tr) = (g.timpls[own.id].written.get().expect("this impl has a text"), g.timpls[own.id].tr);
        if counts.consts != 0 {
            let [of_own, of_asked] = [f, asked].map(|f| &Door::func(g, ids::FnId(f.bits())).generics);
            if !self.consts_fit(what, generics, (of_own, own.kinds.len()), (of_asked, own.args.len(), tr)) {
                return;
            }
        }
        let args = self.args_of_item(own, &wanted.header.kinds, &is.header.kinds);
        let told = self.wrong.len();
        self.signature_fits(own, (f, is), (asked, wanted), &args);
        if self.wrong.len() == told {
            let header = g.header_of_impl(im);
            let args = self.written_args_of_item(header, &wanted.header.kinds, &is.header.kinds);
            self.lifetimes_of_fn_fit(header, is, wanted, &args, fun.sig - 1);
        }
    }
    /// `unsafe`, `extern` and the like.
    fn marks_fit(&mut self, fun: &Func, of_trait: &Func) -> bool {
        let g = self.g;
        let msg = format!("method `{}` has an incompatible type for trait", g.name(fun.name));
        let label = if fun.feat && !of_trait.unsaf {
            let at = crate::attr::attr_of(g, fun.sig - 1, "target_feature");
            self.tell(CompileError::new(at, "cannot be applied to safe trait method: `#[target_feature(..)]`"));
            return false;
        } else if fun.unsaf != of_trait.unsaf && !fun.feat {
            let word = |f: &Func| if f.unsaf { "unsafe" } else { "safe" };
            format!("expected {} fn, found {} fn", word(of_trait), word(fun))
        } else if (fun.cabi || of_trait.cabi) && (g.fn_marks(fun) ^ g.fn_marks(of_trait)) & !6 != 0 {
            "they have different ABIs".into()
        } else {
            return true;
        };
        self.tell(CompileError::new(fun.sig - 1, msg).with_code(53).label(label));
        false
    }
    fn self_fits(&mut self, fun: &Func, of_trait: &Func) -> bool {
        if fun.has_self == of_trait.has_self {
            return true;
        }
        let g = self.g;
        let (with, here, there, code) = if fun.has_self {
            (fun, "impl", "trait", 185)
        } else {
            (of_trait, "trait", "impl", 186)
        };
        let end = (with.sig + 1..).find(|q| g.tok(*q) == kw(s::SELF)).expect("it takes `self`");
        let mut written = String::new();
        g.write_text(with.sig + 1, end + 1, &mut written);
        let written = written.replace(' ', "").replace("mut", "mut ");
        let name = g.name(fun.name);
        let msg = format!("method `{name}` has a `{written}` declaration in the {here}, but not in the {there}");
        self.tell(CompileError::new(crate::attr::head_of(g, fun.sig - 1), msg).with_code(code));
        false
    }
    fn param_count_fits(&mut self, fun: &Func, of_trait: &Func) -> bool {
        let (own, asked) = (fun.params.len(), of_trait.params.len());
        if own == asked && fun.vari == of_trait.vari {
            return true;
        }
        let g = self.g;
        let at = match own {
            0 => fun.sig - 1,
            _ if fun.has_self => fun.sig + 1,
            _ => crate::spans::sig_type(g, fun.sig, 0),
        };
        let (name, tr) = (g.name(fun.name), g.name(g.traits[of_trait.of_trait().expect("it is in one")].name));
        let plural = if own == 1 { "" } else { "s" };
        let msg =
            format!("method `{name}` has {own} parameter{plural} but the declaration in trait `{tr}::{name}` has {asked}");
        self.tell(CompileError::new(at, msg).with_code(50));
        false
    }
    fn signature_fits(&mut self, own: &OfImpl, own_fn: (FnId, &Signature), asked: (FnId, &Signature), args: &[Term]) {
        let g = self.g;
        let w = &g.terms;
        let (f, is) = own_fn;
        let fun = &g.fns[f];
        // Bounds that are the trait's, for each parameter that is the fn's own.
        let own_clauses = |id: FnId, read: &Signature, around: &declared::Header| {
            let kinds = &read.header.kinds;
            // Within a `default impl` its trait holds.
            let is_around = |clause: &Term| around.clauses.contains(clause) || around.of.is_some_and(|of| of.1 == *clause);
            let clauses = read.header.clauses.iter().filter(|clause| !is_around(clause)).copied();
            let mut all = g.schemes(&clauses.collect::<Vec<_>>());
            g.sized_params(kinds, g.relaxed_params(id), &mut all);
            all
        };
        let of_trait = g.header_of_trait(g.timpls[own.id].tr);
        let written = g.timpls[own.id].written.get().expect("this impl has a text");
        let mut said = own.said.clone();
        for clause in own_clauses(asked.0, asked.1, of_trait) {
            let subject = g.subject(clause.erased);
            let is_of_trait = matches!(w.kind(subject), Kind::Param(n) if (n as usize) < own.args.len())
                && !asked.1.header.clauses.contains(&clause.written);
            if !is_of_trait {
                said.push(same(self.asker.instantiate(clause, args)));
            }
        }
        let needs = own_clauses(f, is, g.header_of_impl(written));
        let asked_parts: Vec<Scheme> = asked.1.parts.iter().copied().map(same).collect();
        let given = is.parts.clone();
        let is_plain = asked_parts.iter().zip(&given).all(|(asked, given)| {
            *given == self.asker.instantiate(*asked, args)
        });
        if is_plain && needs.iter().all(|need| said.contains(&same(need.erased)) || own.said.contains(need)) {
            return;
        }
        self.assume(&is.header.kinds, said);
        for need in &needs {
            // `[T]: Sized` holds here if the trait says it, though it never does.
            if self.fails(need.erased).is_some() {
                return self.tell(stricter(fun.sig - 1));
            }
        }
        // An `impl Trait` in the result of a trait's fn is whatever the impl gives there.
        let mut unnamed = vec![];
        let count = fun.params.len() as usize;
        for (i, (asked, given)) in asked_parts.into_iter().zip(given).enumerate() {
            let wanted = self.asker.instantiate(asked, args);
            for part in self.unnamed_in(wanted) {
                unnamed.push((part, self.asker.variable(VarKind::Type)));
            }
            let wanted = self.with_given(wanted, &unnamed);
            let fits = if i < count { self.is_subtype(wanted, given) } else { self.is_subtype(given, wanted) };
            if !fits {
                let msg = format!("method `{}` has an incompatible type for trait", g.name(fun.name));
                let at = crate::spans::sig_type(g, fun.sig, i as u32);
                let error = CompileError::new(at, msg).with_code(53).label(self.label(wanted, given));
                return self.tell(error);
            }
        }
        let at = crate::spans::sig_type(g, fun.sig, fun.params.len() as u32);
        for (part, _) in &unnamed {
            let Kind::Assoc(id) = self.asker.terms.kind(*part) else { continue };
            let args = self.asker.terms.children(*part).to_vec();
            let row = si::Items::assoc(g, id).expect("a trait has it");
            for clause in row.bounds.iter().chain(&row.inner_bounds) {
                let goal = self.asker.instantiate(*clause, &args);
                let goal = self.with_given(goal, &unnamed);
                let goal = self.asker.resolve(goal);
                self.demand(goal, at);
            }
        }
    }
    /// Those in `ty` that stand for an `impl Trait` in the result of a trait's fn.
    fn unnamed_in(&self, ty: Term) -> Vec<Term> {
        let is_unnamed =
            |kind: Kind| matches!(kind, Kind::Assoc(id) if self.g.atys[ATyId::at(id.0)].name == s::IMPL);
        let mut found = vec![];
        self.asker.terms.visit(ty, &mut |part| {
            if is_unnamed(self.asker.terms.kind(part)) {
                found.push(part)
            }
            true
        });
        found
    }
    pub(super) fn has_unnamed(&self, ty: Term) -> bool {
        !self.unnamed_in(ty).is_empty()
    }
    /// `ty` with what stands beside these parts in place of them.
    fn with_given(&mut self, ty: Term, given: &[(Term, Term)]) -> Term {
        if given.is_empty() {
            return ty;
        }
        let of = |part: Term| given.iter().find(|pair| pair.0 == part).map(|pair| pair.1);
        self.asker.terms.map(ty, &mut |_, part, _| of(part))
    }
}

#[cold]
fn stricter(at: u32) -> CompileError {
    CompileError::new(at, "impl has stricter requirements than trait").with_code(276)
}
