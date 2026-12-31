//! What declarations demand and promise, for the rows of the solver and of bodies: read once from the text, with its
//! lifetimes and each `for<..>`.
use super::declared::{read_or_fail, Header, OfItem, Reader, Signature, Unread};
use super::kept::part;
use super::*;
use crate::keys::WrittenId;
use crate::lex::{tok, Token as _};

/// The headers that have been read. What they say is the same at each stage of the declarations.
pub struct Headers {
    traits: Table<Header>,
    impls: Table<Header>,
    types: Table<Header>,
}
impl Headers {
    pub fn new() -> Self {
        Headers { traits: Table::new(), impls: Table::new(), types: Table::new() }
    }
}
/// The other declarations that have been read.
pub struct Said {
    /// With the types of all fields.
    types: Table<(Header, Vec<Term>)>,
    fns: Table<Signature>,
    /// Associated types in impls, by the token behind the name.
    values: Found<u32, OfItem>,
    /// The types of constants and statics, and what is around these.
    consts: Table<(Header, Term)>,
}
impl Said {
    pub fn new() -> Self {
        Said {
            types: Table::new(),
            fns: Table::new(),
            values: Found::new(),
            consts: Table::new(),
        }
    }
}

/// What stays for whoever asks later must be whole.
fn read_to_keep<T>(read: Result<T, Unread>) -> T {
    let read = read_or_fail(read);
    if super::rows::has_put_off() {
        fail(0, "a constant in this declaration is not evaluated yet");
    }
    read
}

impl G {
    pub(super) fn header_of_trait(&self, tr: TraitId) -> &Header {
        if let Some(owner) = self.other_owner(tr) {
            return owner.header_of_trait(tr);
        }
        let read = || {
            if let Some(kept) = self.kept(self.traits[tr].said, part::HEAD) {
                return kept;
            }
            let read = || read_to_keep(Reader::new(self).of_trait(tr));
            heads::while_reading(self, heads::Part::HeaderOfTrait(tr), (self.traits[tr].name, self.traits[tr].tok), read)
        };
        self.answers().headers.traits.get(tr.bits(), read)
    }
    pub fn header_of_impl(&self, id: WrittenId) -> &Header {
        let read = || {
            let kept = self.kept(self.impl_at(id).said, part::HEAD);
            kept.unwrap_or_else(|| read_to_keep(Reader::new(self).of_impl(self.impl_at(id))))
        };
        self.answers().headers.impls.get(id.bits(), read)
    }
    /// Without the fields, whose types may ask for just that.
    pub(super) fn head_of_type(&self, a: AdtId) -> &Header {
        if let Some(owner) = self.other_owner(a) {
            return owner.head_of_type(a);
        }
        let read = || {
            let kept = self.kept(self.adts[a].said, part::HEAD);
            kept.unwrap_or_else(|| read_to_keep(Reader::new(self).head_of_type(a)))
        };
        self.answers().headers.types.get(a.bits(), read)
    }
    pub(super) fn header_of_type(&self, a: AdtId) -> &(Header, Vec<Term>) {
        self.fields_of_type(a)
            .expect("only a body that computes a length in this type asks while it is read")
    }
    /// The same. `None`: this thread is reading the fields already, for a length in one of them whose body names the
    /// very type, or its rows, on which this stands.
    pub(super) fn fields_of_type(&self, a: AdtId) -> Option<&(Header, Vec<Term>)> {
        let table = &self.answers().said.types;
        table.there(a.bits()).or_else(|| {
            if self.with_fields(a).state != FieldsAre::Read {
                return None;
            }
            let read = || match self.kept(self.adts[a].said, part::INSIDE) {
                Some(fields) => (self.head_of_type(a).clone(), fields),
                None => read_to_keep(Reader::new(self).of_type(a)),
            };
            heads::while_reading_fields(a, || table.get(a.bits(), read))
        })
    }
    /// That of the trait or impl that a fn is in.
    pub(super) fn header_around(&self, f: FnId) -> Option<&Header> {
        let fun = &self.fns[f];
        match (fun.of_trait(), fun.imp.get()) {
            (Some(tr), _) => Some(self.header_of_trait(tr)),
            (None, Some(id)) => Some(self.header_of_impl(id)),
            (None, None) => None,
        }
    }
    /// One that has a text.
    pub(super) fn signature_of_fn(&self, f: FnId) -> &Signature {
        let said = &self.answers().said.fns;
        said.there(f.bits()).unwrap_or_else(|| self.signature_by(f, &mut Reader::new(self)))
    }
    /// The same for who has a reader.
    pub(super) fn signature_by<'g>(&'g self, f: FnId, reader: &mut Reader<'g>) -> &'g Signature {
        if let Some(owner) = self.other_owner(f) {
            return owner.signature_of_fn(f);
        }
        self.answers().said.fns.get(f.bits(), || {
            let fun = &self.fns[f];
            if let Some(kept) = self.kept(fun.said, part::HEAD) {
                return kept;
            }
            heads::while_reading(self, heads::Part::Signature(f), (fun.name, fun.sig), || {
                let none = Header::default();
                let around = self.header_around(f).unwrap_or(&none);
                // Within a `default impl` its trait holds, though the impl does not say so to anybody else.
                let mut inside = Header::default();
                let is_default = fun.imp.get().is_some_and(|id| self.impl_at(id).part);
                let around = match around.of.filter(|_| is_default) {
                    Some((_, goal)) => {
                        inside.clone_from(around);
                        inside.clauses.push(goal);
                        &inside
                    }
                    None => around,
                };
                read_to_keep(reader.of_fn(f, around))
            })
        })
    }
    /// Does its signature stand in the text? Also where the body does not, or there is none.
    pub(super) fn has_text(&self, f: FnId) -> bool {
        let fun = &self.fns[f];
        f >= NBF && fun.sig != 0 && !fun.derived() && !matches!(fun.code.get(), FnCode::Start(_) | FnCode::Lost)
    }

    /// `T: Sized` for each type among the parameters of this header that does not say otherwise.
    pub(super) fn sized_by_header(&self, header: &Header, out: &mut Vec<Scheme>) {
        let w = &self.terms;
        let types = (0..).zip(&header.kinds).filter(|(_, kind)| **kind == ParamKind::Type);
        for param in types.map(|(n, _)| w.make(Kind::Param(n), &[])) {
            // `T: ?Sized`, or as std says it, `T: PointeeSized`.
            let is_plain = |goal: &Term| {
                matches!(w.kind(*goal), Kind::Trait(id) if self.is_plain_trait(id)) && w.children(*goal)[0] == param
            };
            if !header.relaxed.contains(&param) && !header.clauses.iter().any(is_plain) {
                out.extend(self.is_sized(param));
            }
        }
    }
    /// One that all types have which this compiler knows.
    fn is_plain_trait(&self, id: ids::TraitId) -> bool {
        matches!(self.traits[TraitId::at(id.0)].lang.get(), Some(La::MSIZED | La::PSIZED))
    }
    /// Goals as they are written, each once.
    pub(super) fn schemes(&self, goals: &[Term]) -> Vec<Scheme> {
        let mut all: Vec<Scheme> = vec![];
        for goal in goals {
            if matches!(self.terms.kind(*goal), Kind::Trait(id) if self.is_plain_trait(id)) {
                continue;
            }
            let scheme = self.as_written(*goal);
            if !all.contains(&scheme) {
                all.push(scheme)
            }
        }
        all
    }
    /// A type of a declaration for a body, which knows no lifetimes.
    pub(super) fn without_lifetimes(&self, term: Term) -> Term {
        self.as_written(term).erased
    }
    /// The same for a borrow checker: with all lifetimes, and for all parameters of the text.
    pub(super) fn all_said(&self, f: FnId) -> Option<bi::Said<'_>> {
        if !self.has_text(f) {
            return None;
        }
        let Signature { header, pointer, late, gives, .. } = self.signature_of_fn(f);
        let Header { kinds, clauses, me, of, .. } = header;
        let of = of.map(|(_, goal)| goal);
        let pointer = &self.with_captures(f, *pointer);
        Some(bi::Said { kinds, clauses, me: *me, of, pointer: *pointer, late, gives: *gives, env: None })
    }
    /// The pointer to fn `f` with the lifetimes that its opaque types capture behind the types of these.
    fn with_captures(&self, f: FnId, pointer: Term) -> Term {
        let captures = &self.signature_of_fn(f).captures;
        if captures.is_empty() {
            return pointer;
        }
        // The innermost ones first, so that one within another has them, too.
        fn add(g: &G, terms: &mut Terms, f: FnId, captures: &[(Term, Term)], of: Term, depth: u16) -> Term {
            let kind = terms.kind(of);
            let inside = depth + u16::from(kind.binds());
            let children = terms.children(of).to_vec();
            let mut children: Vec<Term> = children
                .into_iter()
                .map(|child| add(g, terms, f, captures, child, inside))
                .collect();
            let is_its = |id: ids::OpaqueId| g.atys[ATyId::at(id.0)].of.peek().get() == Giver::Fn(f);
            if matches!(kind, Kind::Opaque(id) if is_its(id)) {
                children.extend(captures.iter().map(|(of, _)| terms.inwards(*of, depth)))
            }
            terms.make(kind, &children)
        }
        let mut terms = Terms::new(&self.terms);
        let parts = self.terms.children(pointer);
        let parts: Vec<Term> = parts.iter().map(|part| add(self, &mut terms, f, captures, *part, 0)).collect();
        self.terms.make(self.terms.kind(pointer), &parts)
    }
    /// How many arguments an opaque type has, and how many lifetimes it captures, which stand behind these for a borrow
    /// checker.
    pub(super) fn captured_by(&self, id: ids::OpaqueId) -> (usize, usize) {
        match self.atys[ATyId::at(id.0)].of.peek().get() {
            Giver::Fn(f) if self.has_text(f) => {
                let read = self.signature_of_fn(f);
                (read.header.kinds.len(), read.captures.len())
            }
            _ => (0, 0),
        }
    }
    /// The names of the types and constants among the parameters of a header.
    pub(super) fn names_in(header: &Header) -> Vec<(Space, Symbol, BodyDef)> {
        let is_param = |is: &BodyDef| matches!(is, BodyDef::Param(_) | BodyDef::ConstParam(_));
        header.names.iter().filter(|name| is_param(&name.2)).copied().collect()
    }
    /// The names of the lifetimes of fn `f` for its body: those that a call chooses are numbered behind all parameters.
    pub(super) fn lifetimes_in(&self, f: FnId) -> Vec<(Space, Symbol, BodyDef)> {
        if !self.has_text(f) {
            return vec![];
        }
        let Signature { header, late, .. } = self.signature_of_fn(f);
        let named = header.names.iter().filter(|name| name.0 == Space::Lifetimes).copied();
        let late = (header.kinds.len() as u32..).zip(late).filter_map(|(n, name)| {
            let is = self.terms.make(Kind::Named(n), &[]);
            name.map(|name| (Space::Lifetimes, name, BodyDef::Lifetime(is)))
        });
        named.chain(late).collect()
    }
    /// What the future of `async fn` `f` gives.
    pub(super) fn given_by_fn(&self, f: FnId) -> Option<Term> {
        let read = self.signature_of_fn(f);
        read.gives.map(|gives| self.type_in_fn(read, gives))
    }
    /// A part of the signature that stands within its binder, for a body.
    pub(super) fn type_in_fn(&self, read: &Signature, part: Term) -> Term {
        let w = &self.terms;
        let count = match w.kind(read.pointer) {
            Kind::FnPointer(_, count) => count,
            _ => 0,
        };
        let part = Terms::new(w).open(part, &vec![w.erased(); count as usize]);
        self.without_lifetimes(part)
    }
    /// What fn `f`, which has a text, demands.
    pub(super) fn demands_of_fn(&self, f: FnId) -> Vec<Scheme> {
        self.schemes(&self.signature_of_fn(f).header.clauses)
    }
    /// What an impl demands that `#[derive]` makes of trait `tr` for type `a`: what the type does, and the trait for
    /// each type among its parameters and for the associated types of these in its fields.
    pub(super) fn demands_of_derive(&self, a: AdtId, tr: TraitId) -> Vec<Scheme> {
        let w = &self.terms;
        let (header, fields) = self.header_of_type(a);
        let mut goals = header.clauses.clone();
        // The variant that an enum has by default has no fields.
        if self.adts[a].is_enum() && self.traits[tr].is(La::DEFAULT) {
            return self.schemes(&goals);
        }
        let types = (0..).zip(&header.kinds).filter(|(_, kind)| **kind == ParamKind::Type);
        let mut asked: Vec<Term> = types.map(|(n, _)| w.make(Kind::Param(n), &[])).collect();
        // It asks for `T::Item` where that is written so, not for `<T as Iterator>::Item`.
        let names: Vec<u32> = self.adt_kinds(a).iter().map(|param| param.0).collect();
        let names_item = |at: u32| {
            let is_param = |q: u32| self.tok(q).kind() == k::IDENT && names.contains(&self.tok(q).payload());
            (at..self.end_of_type(at)).any(|q| is_param(q) && self.tok(q + 1) == k::PATH && self.tok(q - 1) != k::PATH)
        };
        let rows = self.fields.slice(self.adts[a].f0, fields.len());
        for (field, _) in fields.iter().zip(rows).filter(|(_, row)| names_item(row.tok)) {
            Terms::new(w).visit(*field, &mut |part| {
                let of_param =
                    matches!(w.kind(part), Kind::Assoc(_)) && matches!(w.kind(w.children(part)[0]), Kind::Param(_));
                if of_param && !asked.contains(&part) {
                    asked.push(part)
                }
                !of_param
            });
        }
        // `T: PartialEq` is `T: PartialEq<T>`.
        let args = |ty: Term| vec![ty; self.trait_kinds(tr).len()];
        goals.extend(
            asked
                .into_iter()
                .map(|ty| w.make(Kind::Trait(ids::TraitId(tr.bits())), &args(ty))),
        );
        self.schemes(&goals)
    }

    /// What the result of fn `f`, which has a text, says of `me`: an opaque type, or in a trait the item without a name
    /// that stands for one. With what is said of types within it, and whether it
    /// has a size.
    pub(super) fn said_of_unnamed(
        &self,
        f: FnId,
        me: &dyn Fn(Kind) -> bool,
    ) -> Option<(Term, Vec<Scheme>)> {
        let w = &self.terms;
        let read = self.signature_of_fn(f);
        let itself = |term: Term| {
            let mut at = term;
            // `impl A<B: C>` says something of an associated type.
            while !me(w.kind(at)) && matches!(w.kind(at), Kind::Assoc(_)) {
                at = w.children(at)[0]
            }
            me(w.kind(at)).then_some(at)
        };
        let said = &read.of_opaques;
        let about = |goal: &Term| itself(self.subject(*goal));
        let mut goals: Vec<Term> = said.clauses.iter().copied().filter(|goal| about(goal).is_some()).collect();
        let mut found = goals.first().and_then(about).or(said.relaxed.iter().copied().find_map(itself));
        let mut is_relaxed = found.is_some_and(|me| said.relaxed.contains(&me));
        let result = *w.children(read.pointer).last().expect("the result comes last");
        if let Some(gives) = read.gives.filter(|_| me(w.kind(result))) {
            // The future gives what stands in the text.
            let tr = self.lang_trait(Self::flow_tr(self.flow_of(&self.fns[f])))?;
            let output = w.make(Kind::Assoc(ids::AssocId(self.traits[tr].t0.bits())), &[result]);
            goals =
                vec![w.make(Kind::Trait(ids::TraitId(tr.bits())), &[result]), w.make(Kind::Equal, &[output, gives])];
            (found, is_relaxed) = (Some(result), false);
        }
        // The lifetimes that a call chooses are not told apart in what its result is.
        let count = match w.kind(read.pointer) {
            Kind::FnPointer(_, count) => count,
            _ => 0,
        };
        let any = vec![w.erased(); count as usize];
        let to_own = |term: Term| Terms::new(w).open(term, &any);
        let itself = self.as_written(to_own(found?)).erased;
        // Those that it captures have places behind its types.
        let with_captures = |term: Term| {
            Terms::new(w).map(term, &mut |terms, part, depth| {
                if !terms.kind(part).is_lifetime() {
                    return None;
                }
                // The value of a future stands in the signature, bounds are apart from it.
                let is_it = |terms: &mut Terms, (inside, said): (Term, Term)| match read.gives {
                    Some(_) => terms.inwards(inside, depth) == part,
                    None => said == part,
                };
                let place = read.captures.iter().position(|of| is_it(terms, *of));
                Some(match (terms.kind(part), place) {
                    (_, Some(place)) => w.make(Kind::Named((read.header.kinds.len() + place) as u32), &[]),
                    (Kind::Static | Kind::Bound(..), None) => part,
                    (_, None) => w.erased(),
                })
            })
        };
        let goals: Vec<Term> = if read.captures.is_empty() {
            goals.into_iter().map(to_own).collect()
        } else {
            goals.into_iter().map(with_captures).collect()
        };
        let mut all = self.schemes(&goals);
        if !is_relaxed {
            all.extend(self.is_sized(itself));
        }
        Some((itself, all))
    }
    /// The parameters of an impl, the goal that it proves, and what it demands.
    pub(super) fn said_by_impl(&self, i: TImplId) -> (Box<[ParamKind]>, Scheme, Vec<Scheme>) {
        let w = &self.terms;
        let im = &self.timpls[i];
        let of = ids::TraitId(im.tr.bits());
        let proves = if im.neg { Kind::NotTrait(of) } else { Kind::Trait(of) };
        if let Some(id) = im.written.get() {
            let header = self.header_of_impl(id);
            let (_, goal) = header.of.expect("it is an impl of a trait");
            // The copy for what is behind an opaque type is not for the type in the text.
            let head = if im.shown {
                same(w.make(proves, &self.trait_args(im.tr, &im.args)))
            } else {
                self.as_written(w.make(proves, w.children(goal)))
            };
            let mut clauses = self.schemes(&header.clauses);
            self.sized_params(&header.kinds, im.rlx_said(), &mut clauses);
            // `impl A for <u8 as B>::C` is found under the type that this is.
            // If that hangs on this impl, it stays as it is written.
            let has_types = w.has(head.written, derust_traits::term::Flags::ASSOC);
            let entered = has_types.then(|| heads::enter(heads::Part::Header(i))).flatten();
            let head = if entered.is_some() {
                let t = self.answers();
                self.as_written(self.with_types_told(head.written, t.envs.add(w, clauses.clone())))
            } else {
                head
            };
            return (header.kinds.clone().into(), head, clauses);
        }
        // Made by `#[derive]`.
        let a = self.type_derived(i);
        let kinds = self.kinds_of_type(a);
        let mut clauses = self.demands_of_derive(a, im.tr);
        self.sized_params(&kinds, im.rlx_said(), &mut clauses);
        let me = self.head_of_type(a).me.expect("a type has one");
        let args = vec![me; self.trait_kinds(im.tr).len()];
        (kinds, self.as_written(w.make(proves, &args)), clauses)
    }

    /// What impl `id` gives for the associated type `name` of its trait, for its own parameters and those of that type.
    /// `None`: it leaves it out.
    pub(super) fn value_in_impl(&self, id: WrittenId, name: u32) -> Option<Scheme> {
        let kept: Option<Vec<(u32, Term)>> = self.kept(self.impl_at(id).said, part::INSIDE);
        let value = match kept.and_then(|all| all.into_iter().find(|value| value.0 == name)) {
            Some((_, value)) => Some(value),
            // Perhaps it was wrong, or a `cfg` or a macro stands in the way.
            None => self.read_value(id, name),
        };
        value.map(|value| self.as_written(value))
    }
    /// The same from the text.
    pub(super) fn read_value(&self, id: WrittenId, name: u32) -> Option<Term> {
        let at = self.item_in_impl(id, name)?;
        self.value_at(self.impl_at(id), at, self.header_of_impl(id)).value
    }
    /// What the text of an impl says of its associated type behind whose name `at` is. `around`: the header of the impl.
    pub(super) fn value_at(&self, im: &Impl, at: u32, around: &Header) -> &OfItem {
        self.answers().said.values.get(at, || read_to_keep(Reader::new(self).of_value(im, at, around)))
    }
    /// The type of a constant or static, whose `:` is at its token, in what is around it.
    pub(super) fn type_of_const(&self, c: ConstId) -> &(Header, Term) {
        self.answers().said.consts.get(c.bits(), || {
            let mut reader = Reader::new(self);
            let header = read_to_keep(reader.around_const(c));
            let ty = read_to_keep(reader.type_at(&header, self.consts[c].module, self.consts[c].tok + 1));
            (header, ty)
        })
    }
    /// The parameters of an alias, and its type for these.
    pub(super) fn read_alias(&self, a: AliasId) -> (Header, Term) {
        self.kept(self.aliases[a].said, part::HEAD).unwrap_or_else(|| {
            let (header, ty, _) = read_or_fail(Reader::new(self).of_alias(a));
            (header, ty)
        })
    }
    /// What a trait says of its associated type `it`.
    pub(super) fn read_item(&self, it: ATyId) -> OfItem {
        let around = self.header_of_trait(self.trait_of(it));
        let kept = self.kept(self.atys[it].said, part::HEAD);
        kept.unwrap_or_else(|| read_or_fail(Reader::new(self).of_item(it, around)))
    }
    /// The same for the item without a name that stands for an `impl Trait` in the result of one of the trait's fns:
    /// what the impl's fn has at that place. rustc: `collect_return_position_impl_trait_in_trait_tys`.
    pub(super) fn value_of_unnamed(&self, i: TImplId, it: ATyId) -> Option<Scheme> {
        let w = &self.terms;
        let im = &self.timpls[i];
        let x = &self.traits[im.tr];
        let is_it = |term: Term| w.kind(term) == Kind::Assoc(ids::AssocId(it.bits()));
        let result = |f: FnId| {
            *w.children(self.signature_of_fn(f).pointer)
                .last()
                .expect("the result comes last")
        };
        for n in 0..x.nf {
            let of_trait = x.f0.nth(n);
            if im.items == 0 || !self.has_text(of_trait) {
                continue;
            }
            let own = self.iitems[(im.items + n) as usize];
            if own.is_none() {
                continue;
            }
            let own = FnId::of(own.def());
            if !self.has_text(own) {
                continue;
            }
            // The signatures of the crate are read after its fields, one of which may name another item of this impl.
            self.opaques_there(own);
            let Some(value) = self.part_beside(result(of_trait), result(own), &is_it) else {
                continue;
            };
            // The parameters of the impl, then those of the fn, which are the item's own.
            return Some(self.as_written(self.type_in_fn(self.signature_of_fn(own), value)));
        }
        None
    }
    /// The rows of the opaque types of `f` are there, by its text alone.
    fn opaques_there(&self, f: FnId) {
        if !self.opaques_made.peek() && f >= self.base.fns.max(NBF) && self.fns[f].opaques.is_none() {
            super::rows::Rows::new(self).make_opaques(f)
        }
    }
    /// Where a part of `pattern` is what is looked for, `term` has this. The two are alike around it.
    fn part_beside(&self, pattern: Term, term: Term, is_it: &dyn Fn(Term) -> bool) -> Option<Term> {
        if is_it(pattern) {
            return Some(term);
        }
        let w = &self.terms;
        let (parts, beside) = (w.children(pattern), w.children(term));
        let sides = parts.iter().zip(beside).filter(|_| parts.len() == beside.len());
        sides
            .into_iter()
            .find_map(|(part, beside)| self.part_beside(*part, *beside, is_it))
    }
    /// What the body in the trait itself makes such an item: its own opaque type, for the parameters of the item.
    pub(super) fn default_of_unnamed(&self, it: ATyId) -> Option<Scheme> {
        let own = self.atys[it].defines.get()?;
        let w = &self.terms;
        let args = self.declared_args(self.assoc_kinds(it));
        Some(same(w.make(Kind::Opaque(ids::OpaqueId(own.bits())), &args)))
    }
    /// Behind the name of associated type `name` in impl `id`.
    pub(super) fn item_in_impl(&self, id: WrittenId, name: u32) -> Option<u32> {
        let im = self.impl_at(id);
        if id >= self.base.impls {
            let mut items = self.items(im).iter();
            let item = items.find(|item| item.0 == name && dk(item.1) == d::ATYPE);
            return item.map(|item| self.type_at[di(item.1)]);
        }
        let is_it = |q: u32| self.tok(q) == kw(s::TYPE) && self.tok(q + 1) == tok(k::IDENT, name);
        let mut q = im.for_tok.max(im.ty_tok);
        while self.tok(q).kind() != k::LC {
            q += 1;
        }
        let end = q + self.tok(q).payload();
        q += 1;
        while q < end {
            // Only a `cfg` matters here. To look at the others makes room for what they expand to.
            let (mut first, mut has_cfg) = (q, false);
            while self.tok(first) == k::HASH {
                has_cfg |= self.tok(first + 2).kind() == k::IDENT && self.name(self.tok(first + 2).payload()) == "cfg";
                first += 2 + self.tok(first + 1).payload();
            }
            let is_cut_out = has_cfg && crate::collect::attrs(self, q).1.cut_out();
            // To the end of this item.
            q = first;
            while q < end && self.tok(q) != k::SEMI && self.tok(q).kind() != k::LC {
                let token = self.tok(q);
                let is_group = matches!(token.kind(), k::LP | k::LB | k::NTO);
                q += if is_group { token.payload() + 1 } else { 1 };
            }
            // It may begin with `default`.
            let found = (first..first + 2).find(|q| is_it(*q));
            if let Some(at) = found.filter(|_| !is_cut_out) {
                return Some(at + 2);
            }
            q += if self.tok(q).kind() == k::LC {
                self.tok(q).payload() + 1
            } else {
                1
            };
        }
        // A macro in it writes the type, as in those of `Pattern`: that stands beside the fns, which are known.
        let x = &self.timpls[im.id];
        let fns = self.iitems.slice(x.items as usize, self.traits[x.tr].nf as usize).iter();
        let sigs = fns.filter(|f| f.is_some()).map(|f| self.fns[FnId::of(f.def())].sig);
        let sig = sigs.into_iter().find(|q| *q >= crate::X0)?;
        // All that this macro wrote: what other macros did is parted from it by the contexts of their tokens.
        let same = |q: &u32| !matches!(self.tok(*q).kind(), 63 | k::EOF);
        let before = (crate::X0..sig).rev().take_while(same).find(|q| is_it(*q));
        let found = before.or_else(|| (sig..NONE).take_while(same).find(|q| is_it(*q)));
        found.map(|q| q + 2)
    }

    /// The type that a clause is about, without any `for<..>`: `A` in `A: B` and in `<A as B>::C == D`.
    pub(super) fn subject(&self, clause: Term) -> Term {
        let w = &self.terms;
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
        let w = &self.terms;
        let header = self.header_of_trait(tr);
        let me = header.me.expect("a trait has one");
        let goals = header.clauses.iter().copied();
        let of_self = goals.filter(|goal| self.subject(*goal) == me && !w.kind(*goal).is_lifetime());
        self.schemes(&of_self.chain(header.implied.iter().copied()).collect::<Vec<_>>())
    }
    /// `declared`, a goal for the parameters of a trait that stands within `for<..>` with `count` lifetimes, for these
    /// arguments, which may name them.
    fn within_for(&self, declared: Term, args: &[Term], count: u16) -> Term {
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let goal = asker.instantiate(Scheme { erased: declared, written: declared }, args);
        let mut terms = Terms::new(&self.terms);
        // Two binders become one: first its own lifetimes, then those from outside.
        let (inside, own) = match terms.kind(goal) {
            Kind::ForAll(own) => (terms.child(goal, 0), own),
            _ => (goal, 0),
        };
        let mut all = [inside];
        if terms.kind(goal) != terms.kind(inside) {
            all[0] = terms.map(inside, &mut |terms, part, depth| match terms.kind(part) {
                Kind::Bound(outwards, n) if outwards == depth + 1 => Some(terms.make(Kind::Bound(depth, own + n), &[])),
                Kind::Bound(outwards, n) if outwards > depth + 1 => Some(terms.make(Kind::Bound(outwards - 1, n), &[])),
                _ => None,
            });
        }
        if own + count == 0 {
            return all[0];
        }
        match terms.in_order(&mut all).len() as u16 {
            0 => all[0],
            named => terms.make(Kind::ForAll(named), &all),
        }
    }
    /// With all that the traits in them demand of `Self`, also of its associated types.
    pub(super) fn elaborated(&self, l: Vec<Scheme>) -> Vec<Scheme> {
        let w = &self.terms;
        /// So many are looked through one by one: nearly always there are fewer.
        const FEW: usize = 16;
        let mut seen: FxHashSet<Scheme> = Default::default();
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
                if all.len() > FEW && seen.is_empty() {
                    seen.extend(&all);
                }
                let is_new = if seen.is_empty() { !all.contains(&above) } else { seen.insert(above) };
                if is_new {
                    all.push(above);
                }
            }
        }
        all
    }
}
