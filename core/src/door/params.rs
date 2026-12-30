//! The parameters of items and what is asked of them. Today's rows count no lifetimes among them, the new parts do, as
//! rustc does: `numbered` leads from one to the other.
use super::*;
use derust_traits::{solve::Pending, term::Flags};

impl G {
    /// Of the lists at these `<`, names and kinds. `me`: the first is the `Self` of a trait.
    pub(super) fn listed_params(&self, me: bool, lists: &[u32]) -> Vec<(u32, ParamKind)> {
        let mut l = vec![];
        if me {
            l.push((s::SELFTY, ParamKind::Type));
        }
        for q in lists.iter().filter(|q| **q & !GC != 0) {
            self.generics(*q, |sym, at| {
                let is_const = self.tok(at - 1) == kw(s::CONST);
                l.push((sym, if is_const { ParamKind::Const } else { ParamKind::Type }))
            });
        }
        l
    }
    /// The same for bodies, with the types of those that are constants. `lists`: of the impl or trait, and its own.
    /// `outer`: the parameters of the trait, if they are those of one, which has its lifetimes among them.
    pub(super) fn generics_at(&self, module: ModId, of_trait: Option<TraitId>, lists: [u32; 2]) -> bi::Generics {
        let kinds: Box<[ParamKind]> = match of_trait {
            Some(tr) => {
                let own = Self::only_kinds(&self.listed_params(false, &lists[1..]));
                self.trait_kinds(tr).iter().chain(&own).copied().collect()
            }
            None => Self::only_kinds(&self.listed_params(false, &lists)),
        };
        let consts = if kinds.contains(&ParamKind::Const) {
            let all = crate::fx::parameters(self, module, lists, of_trait.is_some());
            let numbered = all.iter().zip(0..);
            numbered
                .filter_map(|(p, n)| Some(bi::ConstParam { number: number_among(&kinds, n), ty: self.term(p.1?) }))
                .collect()
        } else {
            Box::default()
        };
        bi::Generics { kinds, outer: 0, unnamed: 0, consts }
    }
    /// All parameters of a trait as the new parts number them: `Self`, its lifetimes, then the others.
    pub(super) fn trait_kinds(&self, tr: TraitId) -> &[ParamKind] {
        self.answers().trait_kinds.get(tr.bits(), || {
            let lifetimes = self.lifes_of(self.traits[tr].lt).map(|_| ParamKind::Lifetime);
            let others = self.trait_params(tr).iter().map(|param| param.1);
            let me = others.clone().take(1);
            me.chain(lifetimes).chain(others.skip(1)).collect()
        })
    }
    /// Those of an associated type: the trait's, then its own, of which the lifetimes come first.
    pub(super) fn assoc_kinds(&self, it: ATyId) -> &[ParamKind] {
        self.answers().assoc_kinds.get(it.bits(), || {
            let x = &self.atys[it];
            let mut kinds = self.trait_kinds(self.trait_of(it)).to_vec();
            kinds.extend((0..self.own_life_count(it)).map(|_| ParamKind::Lifetime));
            let own = self.listed_params(false, &[x.gt]);
            // An `impl Trait` in the result of a trait's fn has the parameters of that fn, and no list of its own.
            let unnamed = (x.np as usize).saturating_sub(own.len());
            kinds.extend(own.iter().map(|param| param.1));
            kinds.extend(std::iter::repeat_n(ParamKind::Type, unnamed));
            kinds
        })
    }
    /// A term that numbers the parameters of its item as today's rows do, with the numbers that they have among
    /// `kinds`.
    pub(super) fn numbered(&self, term: Term, kinds: &[ParamKind]) -> Term {
        if !kinds.contains(&ParamKind::Lifetime) {
            return term;
        }
        self.with_params(term, &|n| number_among(kinds, n))
    }
    /// The way back.
    pub(super) fn numbered_as_rows(&self, term: Term, kinds: &[ParamKind]) -> Term {
        if !kinds.contains(&ParamKind::Lifetime) {
            return term;
        }
        self.with_params(term, &|n| number_in_rows(kinds, n))
    }
    fn with_params(&self, term: Term, number: &dyn Fn(u32) -> u32) -> Term {
        Terms::new(&self.answers().terms).map(term, &mut |terms, part, _| match terms.kind(part) {
            Kind::Param(n) => Some(terms.make(Kind::Param(number(n)), &[])),
            _ => None,
        })
    }
    /// The arguments of an item with these parameters, of which `types` has all but the lifetimes: these are erased.
    pub(super) fn among_lifetimes(&self, kinds: &[ParamKind], types: &[Term]) -> Vec<Term> {
        let mut types = types.iter().copied();
        let mut all = vec![];
        for kind in kinds {
            match kind {
                ParamKind::Lifetime => all.push(self.answers().terms.erased()),
                _ => all.extend(types.next()),
            }
        }
        all.extend(types);
        all
    }
    /// What a trait gets, `Self` first, by today's list of its arguments.
    pub(super) fn trait_args(&self, tr: TraitId, args: &Ty) -> Vec<Term> {
        self.among_lifetimes(self.trait_kinds(tr), &self.terms_of(self.trargs(tr, args)))
    }
    /// The item for its own parameters, with erased lifetimes.
    pub(super) fn declared_args(&self, kinds: &[ParamKind]) -> Vec<Term> {
        let w = &self.answers().terms;
        let own = |(n, kind): (u32, &ParamKind)| match kind {
            ParamKind::Lifetime => w.erased(),
            _ => w.make(Kind::Param(n), &[]),
        };
        (0..).zip(kinds).map(own).collect()
    }
    pub(super) fn adt_kinds(&self, a: AdtId) -> &[(u32, ParamKind)] {
        self.answers()
            .type_params
            .get(a.bits(), || self.listed_params(false, &[self.adts[a].gt]))
    }
    /// All parameters of a type as the new parts number them: its lifetimes, then those in today's rows.
    pub(super) fn kinds_of_type(&self, a: AdtId) -> Box<[ParamKind]> {
        let lifetimes = std::iter::repeat_n(ParamKind::Lifetime, self.adt_lifes(a) as usize);
        lifetimes.chain(self.adt_kinds(a).iter().map(|param| param.1)).collect()
    }
    /// `Self` as the declaration of a type says it.
    pub(super) fn declared_type(&self, a: AdtId) -> Term {
        let args = self.declared_args(&self.kinds_of_type(a));
        self.answers().terms.make(Kind::Adt(ids::AdtId(a.bits())), &args)
    }
    pub(super) fn only_kinds(l: &[(u32, ParamKind)]) -> Box<[ParamKind]> {
        l.iter().map(|x| x.1).collect()
    }
    /// As what the header of an impl uses parameter `i`.
    pub(super) fn used_as(&self, ty: Ty, i: u32) -> Option<ParamKind> {
        if mods(ty) != 0 {
            return self.used_as(self.deref(ty).1, i);
        }
        let any = |l: &[Ty]| l.iter().find_map(|t| self.used_as(*t, i));
        match self.tys[ty] {
            Tk::Param(n) => (n == i).then_some(ParamKind::Type),
            Tk::Array(of, n) => match n.ty() {
                Some(n) if n == Ty::param(i) => Some(ParamKind::Const),
                _ => self.used_as(of, i),
            },
            Tk::Slice(of) | Tk::Ptr(of) => self.used_as(of, i),
            Tk::App(a, l) => {
                let l = self.list(l);
                let own = l.iter().position(|t| *t == Ty::param(i));
                own.map(|n| self.adt_kinds(a).get(n).map_or(ParamKind::Type, |x| x.1))
                    .or_else(|| any(l))
            }
            Tk::Tuple(l) => any(self.list(l)),
            Tk::FnPtr(l, _) | Tk::Dyn(_, l, _) => self.used_as(l, i),
            Tk::Proj(it, args) if !self.opaque(it) => {
                let (of, _) = self.own_split(it, args);
                self.used_by_trait(self.trait_of(it), &of, i)
            }
            _ => None,
        }
    }
    /// The same for what a trait gets, `Self` included.
    fn used_by_trait(&self, tr: TraitId, args: &Ty, i: u32) -> Option<ParamKind> {
        let args = self.trargs(tr, args);
        let own = args.iter().position(|t| *t == Ty::param(i));
        own.map(|n| self.trait_params(tr).get(n).map_or(ParamKind::Type, |x| x.1))
            .or_else(|| args.iter().find_map(|t| self.used_as(*t, i)))
    }
    /// `Self` and the parameters of a trait.
    pub(super) fn trait_params(&self, tr: TraitId) -> &[(u32, ParamKind)] {
        let read = || self.listed_params(true, &[self.traits[tr].gt]);
        self.answers().trait_params.get(tr.bits(), read)
    }
    pub(super) fn impl_kinds(&self, i: TImplId) -> Box<[ParamKind]> {
        let im = &self.timpls[i];
        let bounds = self.bounds.slice(im.b0, im.nb as usize);
        let marked = |n: u32| {
            bounds
                .windows(2)
                .any(|b| b[0].tr == COPY && b[1].tr == CLONE && b[0].args == Ty::param(n) && b[1].args == b[0].args)
        };
        (0..im.np)
            .map(|n| {
                if !marked(n) {
                    return ParamKind::Type;
                }
                self.used_by_trait(im.tr, &im.args, n).unwrap_or(ParamKind::Const)
            })
            .collect()
    }
    /// Bounds of an item with the parameters `kinds`, without the two marks of a constant parameter.
    pub(super) fn clauses(&self, l: &[Bound], kinds: &[ParamKind], out: &mut Vec<Scheme>) {
        let w = &self.answers().terms;
        let mut add = |goal: Term| {
            if !out.iter().any(|c| c.erased == goal) {
                out.push(same(goal));
            }
        };
        for b in l {
            let goal = match b.tr.get() {
                Asked::Trait(tr) => {
                    let is_mark = (tr == COPY || tr == CLONE)
                        && b.args.is_param()
                        && kinds.get(number_among(kinds, b.args.param_number()) as usize) == Some(&ParamKind::Const);
                    if is_mark {
                        continue;
                    }
                    let (id, args) = (ids::TraitId(tr.bits()), self.trait_args(tr, &b.args));
                    // `trait A = B + C;` is not known to the solver: who asks for `A` asks for these.
                    if self.traits[tr].is_alias() {
                        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
                        for c in &si::Items::trait_(self, id).expect("each has a row").clauses {
                            add(self.numbered(asker.instantiate(*c, &args), kinds));
                        }
                        continue;
                    }
                    w.make(Kind::Trait(id), &args)
                }
                Asked::Item(it) => {
                    let (of, is) = self.pair(b.args);
                    let of = w.make(Kind::Assoc(ids::AssocId(it.bits())), &self.proj_args(it, of));
                    w.make(Kind::Equal, &[of, self.term(is)])
                }
                Asked::Operator(_) => continue,
            };
            add(self.numbered(goal, kinds));
        }
    }
    /// Something that is known. Today's rows do not say which lifetimes in it a `for<..>` binds, and which are those of
    /// something outside, so it is taken to hold for all: that is too much for some, which only a borrow checker sees,
    /// and never too little. A demand stays as it is.
    pub(super) fn as_fact(&self, fact: Scheme) -> Scheme {
        let mut count = 0;
        let general = Terms::new(&self.answers().terms).map(fact.written, &mut |terms, part, depth| {
            (terms.kind(part) == Kind::Erased).then(|| {
                count += 1;
                terms.make(Kind::Bound(depth, count - 1), &[])
            })
        });
        if count == 0 {
            return fact;
        }
        Scheme { written: self.answers().terms.make(Kind::ForAll(count), &[general]), ..fact }
    }
    /// The head of an impl, where each lifetime is a parameter of its own, numbered from `first` on; and how many
    /// there are.
    pub(super) fn with_own_lifetimes(&self, head: Term, first: u32) -> (Scheme, u32) {
        let mut next = first;
        let written = Terms::new(&self.answers().terms).map(head, &mut |terms, part, _| {
            (terms.kind(part) == Kind::Erased).then(|| {
                next += 1;
                terms.make(Kind::Named(next - 1), &[])
            })
        });
        (Scheme { erased: head, written }, next - first)
    }
    /// The type that a clause is about: `A` in `A: B` and in `<A as B>::C == D`.
    pub(super) fn subject(&self, clause: Scheme) -> Term {
        let w = &self.answers().terms;
        let first = w.children(clause.erased)[0];
        if w.kind(clause.erased) == Kind::Equal {
            w.children(first)[0]
        } else {
            first
        }
    }
    /// With all that the traits in them demand of `Self`, also of its associated types.
    pub(super) fn elaborated(&self, l: Vec<Scheme>) -> Vec<Scheme> {
        let w = &self.answers().terms;
        // Most have nothing above them.
        let mut asker = None;
        let (mut all, mut next) = (l, 0);
        while let Some(goal) = all.get(next).map(|c| c.erased) {
            next += 1;
            let Kind::Trait(id) = w.kind(goal) else { continue };
            let args = w.children(goal);
            // `trait A: B<Item: C>` says something of an associated type, which is known wherever `A` is.
            let x = self.trait_ready(TraitId::at(id.0));
            let row = si::Items::trait_(self, id).expect("each has a row");
            let mut of_items = vec![];
            let bounds = self.bounds.slice(x.b0.nth(x.ns), x.na.saturating_sub(x.ns) as usize);
            self.clauses(bounds, &row.params, &mut of_items);
            for c in row.supers.iter().chain(&of_items) {
                let asker = asker.get_or_insert_with(|| Asker::new(self, Rules::Old, Mode::Check));
                let c = same(asker.instantiate(*c, args));
                if !all.contains(&c) {
                    all.push(c);
                }
            }
        }
        all
    }
    /// The bounds in scope of a body, with what their associated types are, as in rustc: in an impl with `type Item =
    /// u8` the bound `F: Fn(Self::Item)` is one on `Fn(u8)`. What can't be told, or hangs on a lifetime of a `for`,
    /// stays.
    pub(super) fn with_types_resolved(&self, mut clauses: Vec<Scheme>) -> Vec<Scheme> {
        let t = self.answers();
        let has_types = |c: &Scheme| t.terms.has(c.erased, Flags::ASSOC);
        if !clauses.iter().any(has_types) {
            return clauses.into_iter().map(|clause| self.as_fact(clause)).collect();
        }
        let env = t.envs.add(&t.terms, clauses.clone());
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        for clause in clauses.iter_mut().filter(|c| has_types(c)) {
            // What `<T as Trait>::Item == u8` is about stays as it is.
            let whole = clause.erased;
            let about = match t.terms.kind(whole) {
                Kind::Equal => Some(t.terms.children(whole)[0]),
                _ => None,
            };
            let mut found = vec![];
            asker.terms.visit(whole, &mut |part| {
                let is_type = matches!(t.terms.kind(part), Kind::Assoc(_)) && Some(part) != about;
                if is_type && !t.terms.has(part, Flags::SLOT) && !found.contains(&part) {
                    found.push(part)
                }
                !is_type
            });
            let known: Vec<(Term, Term)> = found
                .into_iter()
                .filter_map(|part| {
                    let mut open = vec![];
                    let is = asker.normalize(part, &Pending::new(part, env), &mut open);
                    (open.is_empty() && !is.is_local()).then_some((part, is))
                })
                .collect();
            let new = asker
                .terms
                .map(whole, &mut |_, part, _| known.iter().find(|(old, _)| *old == part).map(|(_, new)| *new));
            if !new.is_local() {
                *clause = same(new)
            }
        }
        clauses.into_iter().map(|clause| self.as_fact(clause)).collect()
    }
    pub(super) fn is_sized(&self, ty: Term) -> Option<Scheme> {
        let t = self.answers();
        Some(same(t.terms.make(Kind::Trait(t.lang.sized?), &[ty])))
    }
    /// `T: Sized` for the parameters that have it: `relaxed` has a bit for each that has not.
    pub(super) fn sized_params(&self, kinds: &[ParamKind], relaxed: u64, out: &mut Vec<Scheme>) {
        for n in self.sized_numbers(kinds, relaxed) {
            out.extend(self.is_sized(self.answers().terms.make(Kind::Param(n), &[])));
        }
    }
    pub(super) fn sized_numbers(&self, kinds: &[ParamKind], relaxed: u64) -> Vec<u32> {
        let has = |n: &u32| {
            let bit = number_in_rows(kinds, *n);
            kinds[*n as usize] == ParamKind::Type && (bit >= 64 || relaxed >> bit & 1 == 0)
        };
        (0..kinds.len() as u32).filter(has).collect()
    }
    pub(super) fn trait_ready(&self, tr: TraitId) -> Trait {
        if self.traits[tr].state == BoundsAre::Unread {
            crate::decls::trait_bounds(self, tr);
        }
        self.traits[tr]
    }
    /// Which of its parameters may have no size.
    pub(super) fn relaxed_params(&self, f: FnId) -> u64 {
        let fun = &self.fns[f];
        if f < NBF {
            return u64::MAX;
        }
        let said = match fun.of_trait() {
            Some(t) if !fun.derived() => (!fun.sized && !self.self_sized(t)) as u64,
            _ if fun.home.is_impl() => self.timpls[fun.home.expect_impl()].rlx,
            _ => 0,
        };
        // Constructors have numbers of their own here.
        if fun.derived() {
            return said;
        }
        let (relaxed, sized) = self.relaxed_read(fun);
        (said | relaxed) & !sized
    }
    pub(super) fn relaxed_type(&self, a: AdtId) -> u64 {
        let x = &self.adts[a];
        if x.gt & !GC == 0 {
            return 0;
        }
        (0..x.np.min(64))
            .filter(|i| crate::fx::relaxed(self, a, *i))
            .map(|i| 1 << i)
            .sum()
    }
}

/// Which of these parameters is the one that today's rows give the number `n`: they count no lifetimes.
pub fn number_among(kinds: &[ParamKind], n: u32) -> u32 {
    let others = (0..).zip(kinds).filter(|(_, kind)| **kind != ParamKind::Lifetime);
    let behind_all = || n + lifetimes_among(kinds);
    others.map(|(at, _)| at).nth(n as usize).unwrap_or_else(behind_all)
}
/// The way back.
pub fn number_in_rows(kinds: &[ParamKind], n: u32) -> u32 {
    n - lifetimes_among(&kinds[..kinds.len().min(n as usize)])
}
fn lifetimes_among(kinds: &[ParamKind]) -> u32 {
    kinds.iter().filter(|kind| **kind == ParamKind::Lifetime).count() as u32
}
