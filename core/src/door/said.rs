//! What declarations demand and promise, for the rows of the solver and of bodies: read once from the text, with its
//! lifetimes and each `for<..>`.
use super::declared::{read_or_fail, Header, Reader, Signature};
use super::*;
use crate::keys::WrittenId;

/// The declarations that have been read.
pub struct Said {
    traits: Table<Header>,
    impls: Table<Header>,
    /// With the types of all fields.
    types: Table<(Header, Vec<Term>)>,
    fns: Table<Signature>,
}
impl Said {
    pub fn new() -> Self {
        Said { traits: Table::new(), impls: Table::new(), types: Table::new(), fns: Table::new() }
    }
}

impl G {
    pub(super) fn header_of_trait(&self, tr: TraitId) -> &Header {
        let read = || read_or_fail(Reader::new(self).of_trait(tr));
        self.answers().said.traits.get(tr.bits(), read)
    }
    pub(super) fn header_of_impl(&self, id: WrittenId) -> &Header {
        let read = || read_or_fail(Reader::new(self).of_impl(self.impl_at(id)));
        self.answers().said.impls.get(id.bits(), read)
    }
    pub(super) fn header_of_type(&self, a: AdtId) -> &(Header, Vec<Term>) {
        let read = || read_or_fail(Reader::new(self).of_type(a));
        self.answers().said.types.get(a.bits(), read)
    }
    /// One that has a text.
    pub(super) fn signature_of_fn(&self, f: FnId) -> &Signature {
        self.answers().said.fns.get(f.bits(), || {
            let fun = &self.fns[f];
            let none = Header::default();
            let around = match (fun.of_trait(), fun.imp.get()) {
                (Some(tr), _) => self.header_of_trait(tr),
                (None, Some(id)) => self.header_of_impl(id),
                (None, None) => &none,
            };
            read_or_fail(Reader::new(self).of_fn(f, around))
        })
    }
    pub(super) fn has_text(&self, f: FnId) -> bool {
        f >= NBF && self.fns[f].is_written() && self.fns[f].sig != 0
    }

    /// Goals as they are written, each once.
    pub(super) fn schemes(&self, goals: &[Term]) -> Vec<Scheme> {
        let mut all: Vec<Scheme> = vec![];
        for goal in goals {
            let scheme = self.as_written(*goal);
            if !all.contains(&scheme) {
                all.push(scheme)
            }
        }
        all
    }
    /// A term of a declaration that numbers its parameters as `from`, for whoever has those of `to`: a fn that is not in
    /// a trait counts no lifetimes there, and those that have no number are erased.
    pub(super) fn renumbered(&self, term: Term, from: &[ParamKind], to: &[ParamKind]) -> Term {
        if from == to {
            return term;
        }
        Terms::new(&self.answers().terms).map(term, &mut |terms, part, _| match terms.kind(part) {
            Kind::Param(n) => {
                let n = params::number_among(to, params::number_in_rows(from, n));
                Some(terms.make(Kind::Param(n), &[]))
            }
            Kind::Named(n) if to.get(n as usize) != Some(&ParamKind::Lifetime) => Some(self.answers().terms.erased()),
            _ => None,
        })
    }
    /// What fn `f`, which has a text, demands, for its parameters as `kinds` has them.
    pub(super) fn demands_of_fn(&self, f: FnId, kinds: &[ParamKind]) -> Vec<Scheme> {
        let header = &self.signature_of_fn(f).header;
        let goals: Vec<Term> = header
            .clauses
            .iter()
            .map(|goal| self.renumbered(*goal, &header.kinds, kinds))
            .collect();
        self.schemes(&goals)
    }
    /// What an impl demands that `#[derive]` makes of trait `tr` for type `a`: what the type does, and the trait for each
    /// type among its parameters and for the associated types of these in its fields.
    pub(super) fn demands_of_derive(&self, a: AdtId, tr: TraitId) -> Vec<Scheme> {
        let w = &self.answers().terms;
        let (header, fields) = self.header_of_type(a);
        let mut goals = header.clauses.clone();
        let types = (0..).zip(&header.kinds).filter(|(_, kind)| **kind == ParamKind::Type);
        let mut asked: Vec<Term> = types.map(|(n, _)| w.make(Kind::Param(n), &[])).collect();
        for field in fields {
            Terms::new(w).visit(*field, &mut |part| {
                let of_param = matches!(w.kind(part), Kind::Assoc(_)) && matches!(w.kind(w.children(part)[0]), Kind::Param(_));
                if of_param && !asked.contains(&part) {
                    asked.push(part)
                }
                !of_param
            });
        }
        // `T: PartialEq` is `T: PartialEq<T>`.
        let args = |ty: Term| vec![ty; self.trait_kinds(tr).len()];
        goals.extend(asked.into_iter().map(|ty| w.make(Kind::Trait(ids::TraitId(tr.bits())), &args(ty))));
        self.schemes(&goals)
    }

    /// The parameters of an impl, the goal that it proves, and what it demands.
    pub(super) fn said_by_impl(&self, i: TImplId) -> (Box<[ParamKind]>, Scheme, Vec<Scheme>) {
        let w = &self.answers().terms;
        let im = &self.timpls[i];
        let of = ids::TraitId(im.tr.bits());
        let proves = if im.neg { Kind::NotTrait(of) } else { Kind::Trait(of) };
        let of_row = |kinds: &[ParamKind]| {
            let args = self.trait_args(im.tr, &im.args);
            self.numbered(w.make(proves, &args), kinds)
        };
        if let Some(id) = im.written.get() {
            let header = self.header_of_impl(id);
            let (_, goal) = header.of.expect("it is an impl of a trait");
            // The copy for what is behind an opaque type is not for the type in the text.
            let head = if im.shown {
                same(of_row(&header.kinds))
            } else {
                self.as_written(w.make(proves, w.children(goal)))
            };
            let mut clauses = self.schemes(&header.clauses);
            self.sized_params(&header.kinds, im.rlx_said(), &mut clauses);
            return (header.kinds.clone().into(), head, clauses);
        }
        if self.traits[im.tr].is_alias() {
            let row = si::Items::trait_(self, of).expect("each has a row");
            let args = Reader::own_args(self, &row.params);
            return (row.params.clone(), self.as_written(w.make(proves, &args)), row.clauses.clone());
        }
        // Made by `#[derive]`.
        let me = self.trargs(im.tr, &im.args)[0];
        let a = crate::impls::adt_no(self, me).expect("what derives is a struct, enum or union");
        let kinds = self.kinds_of_type(a);
        let mut clauses = self.demands_of_derive(a, im.tr);
        self.sized_params(&kinds, im.rlx_said(), &mut clauses);
        let me = self.header_of_type(a).0.me.expect("a type has one");
        let args = vec![me; self.trait_kinds(im.tr).len()];
        (kinds, self.as_written(w.make(proves, &args)), clauses)
    }

    /// The type that a clause is about, without any `for<..>`: `A` in `A: B` and in `<A as B>::C == D`.
    pub(super) fn subject(&self, clause: Term) -> Term {
        let w = &self.answers().terms;
        let inside = Terms::new(w).inside_for(clause);
        let first = w.children(inside)[0];
        if w.kind(inside) == Kind::Equal {
            w.children(first)[0]
        } else {
            first
        }
    }
    /// What holds for `Self` and its associated types wherever trait `tr` does.
    pub(super) fn implied_by(&self, tr: TraitId) -> Vec<Scheme> {
        let count = self.traits_above(tr).len();
        let goals: Vec<Term> = (0..count).flat_map(|n| self.bound_above(tr, n)).copied().collect();
        self.schemes(&goals)
    }
    /// `declared`, a goal for the parameters of a trait that stands within `for<..>` with `count` lifetimes, for these
    /// arguments, which may name them.
    fn within_for(&self, declared: Term, args: &[Term], count: u16) -> Term {
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let goal = asker.instantiate(Scheme { erased: declared, written: declared }, args);
        let mut terms = Terms::new(&self.answers().terms);
        // Two binders become one: first its own lifetimes, then those from outside.
        let (inside, own) = match terms.kind(goal) {
            Kind::ForAll(own) => (terms.child(goal, 0), own),
            _ => (goal, 0),
        };
        let mut all = [inside];
        if terms.kind(goal) != terms.kind(inside) {
            all[0] = terms.map(inside, &mut |terms, part, depth| match terms.kind(part) {
                Kind::Bound(outwards, n) if outwards == depth + 1 => {
                    Some(terms.make(Kind::Bound(depth, own + n), &[]))
                }
                Kind::Bound(outwards, n) if outwards > depth + 1 => {
                    Some(terms.make(Kind::Bound(outwards - 1, n), &[]))
                }
                _ => None,
            });
        }
        if own + count == 0 {
            return all[0];
        }
        match terms.in_order(&mut all) {
            0 => all[0],
            named => terms.make(Kind::ForAll(named), &all),
        }
    }
    /// With all that the traits in them demand of `Self`, also of its associated types.
    pub(super) fn elaborated(&self, l: Vec<Scheme>) -> Vec<Scheme> {
        let w = &self.answers().terms;
        let (mut all, mut next) = (l, 0);
        while let Some(goal) = all.get(next).map(|c| c.written) {
            next += 1;
            let (inside, count) = match w.kind(goal) {
                Kind::ForAll(count) => (w.children(goal)[0], count),
                _ => (goal, 0),
            };
            let Kind::Trait(id) = w.kind(inside) else { continue };
            let row = si::Items::trait_(self, id).expect("each has a row");
            for above in &row.supers {
                let above = self.as_written(self.within_for(above.written, w.children(inside), count));
                if !all.contains(&above) {
                    all.push(above);
                }
            }
        }
        all
    }
}
