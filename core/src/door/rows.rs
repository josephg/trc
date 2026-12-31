//! Today's rows of declarations, made from what the reader of declarations gives: types and bounds as `Ty` and `Bound`,
//! in which lifetimes are erased and not counted among the parameters. Layouts and instances need them.
use super::declared::{read_or_fail, Header, OfItem, Reader};
use derust_body::ty_parse::Demands;
use super::types::Types;
use super::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    static CONSTANTS: Cell<Constants> = const { Cell::new(Constants::Told) };
}
/// Whether the reader is told what a constant in a type is that has to be evaluated.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Constants {
    Told,
    PutOff,
    /// Somebody has asked for one.
    Asked,
}
/// Runs `f` unless that needs a constant evaluated, which may ask for what is still to be read: `None`.
pub fn without_constants<R>(f: impl FnOnce() -> R) -> Option<R> {
    let around = CONSTANTS.replace(Constants::PutOff);
    let done = guard(f);
    let was_asked = CONSTANTS.replace(around) == Constants::Asked;
    match done {
        // What went wrong without the constant does not count.
        _ if was_asked => None,
        Ok(done) => Some(done),
        Err(error) => error.raise(),
    }
}
/// Has something been read without a constant that it needs? Then it is not to be kept.
pub fn has_put_off() -> bool {
    CONSTANTS.get() == Constants::Asked
}
/// For who evaluates one. `true`: not now.
pub fn puts_constant_off() -> bool {
    let is_put_off = CONSTANTS.get() != Constants::Told;
    if is_put_off {
        CONSTANTS.set(Constants::Asked)
    }
    is_put_off
}


/// What an item asks of its parameters.
#[derive(Default)]
pub struct Asked {
    pub bounds: Vec<Bound>,
    /// Parameters that may lack a size: a bit for each of the first 64.
    pub relaxed: u64,
}
/// The header of an impl.
pub struct ImplHead {
    /// The trait and its arguments.
    pub of: Option<(TraitId, Ty)>,
    pub me: Ty,
    /// How many types and constants it has as parameters.
    pub np: u32,
    pub asked: Asked,
}
/// An associated type, as its trait or an impl declares it.
pub struct ItemRow {
    pub bounds: Vec<Bound>,
    pub needs: Asked,
    /// `where Self: Sized`
    pub needs_size_of_self: bool,
    pub relaxed: bool,
    pub value: Option<Ty>,
    /// How many types and constants it has as own parameters.
    pub own: u32,
}
/// The bounds of a trait, in the order in which its row has them.
pub struct TraitRow {
    /// On `Self`.
    pub supers: Vec<Bound>,
    /// On associated types, said in one of these: `trait A: B<X: C>`.
    pub implied: Vec<Bound>,
    pub others: Vec<Bound>,
    /// On its own associated types, as good as written there.
    pub of_items: Vec<(ATyId, Bound)>,
    /// `Self: Sized`
    pub is_sized: bool,
    pub relaxed: u64,
}

/// Makes the rows of one declaration after the other.
pub struct Rows<'g> {
    g: &'g G,
    reader: Reader<'g>,
    traits: HashMap<TraitId, Rc<Header>>,
    impls: HashMap<u32, Rc<Header>>,
    /// `type_at` has come upon a type with an error.
    pub met_error: bool,
}
impl<'g> Rows<'g> {
    pub fn new(g: &'g G) -> Self {
        assert!(g.has_door(), "a crate without core has no declarations");
        Rows { g, reader: Reader::new(g), traits: HashMap::new(), impls: HashMap::new(), met_error: false }
    }

    pub fn g(&self) -> &'g G {
        self.g
    }

    // ---- parts

    /// `term`, of an item with these parameters, which was read at `at`.
    fn ty(&self, term: Term, kinds: &[ParamKind], at: u32) -> Ty {
        Types::new(self.g, kinds)
            .of(term, &mut |ty| self.g.settled(ty))
            .unwrap_or_else(|why| not_told(why, at))
    }
    fn tuple(&self, types: &mut Types, terms: &[Term], at: u32) -> Vec<Ty> {
        types
            .all(terms, &mut |ty| self.g.settled(ty))
            .unwrap_or_else(|why| not_told(why, at))
    }
    /// The rows of one clause.
    fn bounds_of(&self, clause: Term, kinds: &[ParamKind], at: u32, out: &mut Vec<Bound>) {
        let g = self.g;
        let w = &g.answers().terms;
        let mut types = Types::new(g, kinds);
        let clause = Terms::new(w).inside_for(clause);
        let parts = w.children(clause);
        match w.kind(clause) {
            Kind::Trait(id) => {
                let tr = TraitId::at(id.0);
                let is_param = matches!(w.kind(parts[0]), Kind::Param(_));
                match g.traits[tr].lang.get() {
                    // Every parameter has it, unless the row says otherwise.
                    Some(La::TSIZED) if is_param => return,
                    Some(La::PSIZED | La::MSIZED) => return,
                    _ => {}
                }
                let args = self.tuple(&mut types, parts, at);
                out.push(Bound { tr: tr.into(), args: g.on_self(args[0], &args[1..]) });
            }
            Kind::Equal => {
                let Kind::Assoc(id) = w.kind(parts[0]) else { return };
                let it = ATyId::at(id.0);
                let args = self.tuple(&mut types, w.children(parts[0]), at);
                let (of, own) = args.split_at(g.traits[g.trait_of(it)].np as usize);
                let mut args = g.on_self(of[0], &of[1..]);
                if !own.is_empty() {
                    args = g.intern_tuple(&[args, g.intern_tuple(own)])
                }
                let is = self.tuple(&mut types, &parts[1..], at)[0];
                out.push(Bound { tr: Asks::item(it), args: g.intern_tuple(&[args, is]) });
            }
            // The type that stands for a constant is in the way of no `derive`.
            Kind::ConstHasType => {
                let args = self.tuple(&mut types, &parts[..1], at)[0];
                out.extend([COPY, CLONE].map(|tr| Bound { tr: tr.into(), args }));
            }
            // Of lifetimes, and what is known not to hold.
            _ => {}
        }
    }
    fn bounds(&self, clauses: &[Term], kinds: &[ParamKind], at: u32) -> Vec<Bound> {
        let mut out = vec![];
        clauses.iter().for_each(|clause| self.bounds_of(*clause, kinds, at, &mut out));
        out
    }
    fn param_of(&self, term: Term, kinds: &[ParamKind]) -> Option<u32> {
        match self.g.answers().terms.kind(term) {
            Kind::Param(n) => Some(params::number_in_rows(kinds, n)),
            _ => None,
        }
    }
    /// Of a clause `T: Trait` on a parameter: which one, if the trait is this one.
    fn param_with(&self, clause: Term, lang: &[La], kinds: &[ParamKind]) -> Option<u32> {
        let w = &self.g.answers().terms;
        let Kind::Trait(id) = w.kind(clause) else { return None };
        let of = self.g.traits[TraitId::at(id.0)].lang.get()?;
        lang.contains(&of).then(|| self.param_of(w.children(clause)[0], kinds)).flatten()
    }
    fn relaxed(&self, header: &Header, clauses: &[Term]) -> u64 {
        let bit = |n: u32| 1u64.checked_shl(n).unwrap_or(0);
        let by_trait = |lang: &'static [La]| {
            let all = clauses.iter().filter_map(|clause| self.param_with(*clause, lang, &header.kinds));
            all.fold(0, |all, n| all | bit(n))
        };
        let said = header.relaxed.iter().filter_map(|term| self.param_of(*term, &header.kinds));
        let relaxed = said.fold(0, |all, n| all | bit(n)) | by_trait(&[La::PSIZED, La::MSIZED]);
        relaxed & !by_trait(&[La::TSIZED])
    }
    fn asked(&self, header: &Header, clauses: &[Term], at: u32) -> Asked {
        Asked { bounds: self.bounds(clauses, &header.kinds, at), relaxed: self.relaxed(header, clauses) }
    }

    // ---- headers

    fn header_of_trait(&mut self, tr: TraitId) -> Rc<Header> {
        if let Some(header) = self.traits.get(&tr) {
            return header.clone();
        }
        let header = Rc::new(read_or_fail(self.reader.of_trait(tr)));
        self.traits.insert(tr, header.clone());
        header
    }
    fn header_of_impl(&mut self, im: &Impl) -> Rc<Header> {
        if let Some(header) = self.impls.get(&im.ty_tok) {
            return header.clone();
        }
        let header = Rc::new(read_or_fail(self.reader.of_impl(im)));
        self.impls.insert(im.ty_tok, header.clone());
        header
    }

    // ---- rows

    pub fn trait_(&mut self, tr: TraitId) -> TraitRow {
        let g = self.g;
        let x = &g.traits[tr];
        let header = self.header_of_trait(tr);
        let w = &g.answers().terms;
        let me = header.me.expect("a trait has one");
        let kinds = &header.kinds;
        // The type that a clause is about.
        let subject = |clause: Term| {
            let inside = Terms::new(w).inside_for(clause);
            let first = w.children(inside)[0];
            match w.kind(inside) {
                Kind::Equal => w.children(first)[0],
                _ => first,
            }
        };
        let own_args = Reader::own_args(g, kinds);
        let own_item = |ty: Term| match w.kind(ty) {
            Kind::Assoc(id) if g.trait_of(ATyId::at(id.0)) == tr && w.children(ty).starts_with(&own_args) => {
                Some(ATyId::at(id.0))
            }
            _ => None,
        };
        // Is it said of an associated type of one of its own: `<Self::A as B>::C: D`?
        let is_within_own = |ty: Term| {
            let mut ty = ty;
            loop {
                if !matches!(w.kind(ty), Kind::Assoc(_)) {
                    return false;
                }
                ty = w.children(ty)[0];
                if own_item(ty).is_some() {
                    return true;
                }
            }
        };
        let mut row = TraitRow {
            supers: vec![],
            implied: vec![],
            others: vec![],
            of_items: vec![],
            is_sized: header.clauses.iter().any(|clause| self.param_with(*clause, &[La::TSIZED], kinds) == Some(0)),
            relaxed: self.relaxed(&header, &header.clauses),
        };
        for clause in &header.clauses {
            let about = subject(*clause);
            let is_implied = x.is_alias() || header.implied.contains(clause) || is_within_own(about);
            let mut found = vec![];
            self.bounds_of(*clause, kinds, x.tok, &mut found);
            if about == me {
                row.supers.extend(found)
            } else if is_implied {
                row.implied.extend(found)
            } else if let Some(it) = own_item(about) {
                row.of_items.extend(found.into_iter().map(|bound| (it, bound)))
            } else {
                row.others.extend(found)
            }
        }
        row
    }
    fn item_row(&self, item: OfItem, around: usize, at: u32) -> ItemRow {
        let kinds = &item.header.kinds;
        let w = &self.g.answers().terms;
        let is_relaxing = |clause: &Term| match w.kind(*clause) {
            Kind::Trait(id) => self.g.traits[TraitId::at(id.0)].lang.get() == Some(La::PSIZED),
            _ => false,
        };
        ItemRow {
            bounds: self.bounds(&item.bounds, kinds, at),
            needs: self.asked(&item.header, &item.needs, at),
            needs_size_of_self: item.needs.iter().any(|need| self.param_with(*need, &[La::TSIZED], kinds) == Some(0)),
            relaxed: item.relaxed || item.bounds.iter().any(is_relaxing),
            value: item.value.map(|value| self.ty(value, kinds, at)),
            own: kinds[around..].iter().filter(|kind| **kind != ParamKind::Lifetime).count() as u32,
        }
    }
    /// An associated type in the trait that declares it.
    pub fn item(&mut self, it: ATyId) -> ItemRow {
        let around = self.header_of_trait(self.g.trait_of(it));
        let read = read_or_fail(self.reader.of_item(it, &around));
        self.item_row(read, around.kinds.len(), self.g.atys[it].tok)
    }
    /// An associated type in an impl, behind whose name `at` is.
    pub fn value(&mut self, im: &Impl, at: u32) -> ItemRow {
        let around = self.header_of_impl(im);
        let read = read_or_fail(self.reader.of_value(im, at, &around));
        self.enter_said(&read.of_opaques, &around.clauses, &read.header.kinds, at);
        self.item_row(read, around.kinds.len(), at)
    }
    pub fn impl_head(&mut self, im: &Impl) -> ImplHead {
        let g = self.g;
        let header = self.header_of_impl(im);
        let of = header.of.map(|(id, goal)| {
            let args = self.tuple(&mut Types::new(g, &header.kinds), g.answers().terms.children(goal), im.ty_tok);
            (TraitId::at(id.0), g.on_self(args[0], &args[1..]))
        });
        ImplHead {
            of,
            me: self.ty(header.me.expect("an impl is for a type"), &header.kinds, im.ty_tok),
            np: header.kinds.iter().filter(|kind| **kind != ParamKind::Lifetime).count() as u32,
            asked: self.asked(&header, &header.clauses, im.ty_tok),
        }
    }
    pub fn bounds_of_type(&mut self, a: AdtId) -> Vec<Bound> {
        let header = read_or_fail(self.reader.head_of_type(a));
        self.bounds(&header.clauses, &header.kinds, self.g.adts[a].tok)
    }
    /// For the fields of a type, which `type_at` reads. Only the names of its parameters count there.
    pub fn header_of_type(&mut self, a: AdtId) -> Header {
        read_or_fail(self.reader.head_of_type(a))
    }
    pub fn type_at(&mut self, header: &Header, module: ModId, at: u32) -> Ty {
        let term = read_or_fail(self.reader.type_at(header, module, at));
        self.met_error |= self.g.answers().terms.has(term, derust_traits::term::Flags::ERROR);
        self.ty(term, &header.kinds, at)
    }
    pub fn alias(&mut self, a: AliasId) -> Ty {
        let g = self.g;
        let (header, ty, said) = read_or_fail(self.reader.of_alias(a));
        let (kinds, at) = (&header.kinds, g.aliases[a].tok);
        let _w = &g.answers().terms;
        self.enter_said(&said, &header.clauses, kinds, at);
        self.ty(ty, kinds, at)
    }
    /// Enters what is said of the opaque types of an alias, or of an associated type in an impl.
    fn enter_said(&self, said: &Demands, needs: &[Term], kinds: &[ParamKind], at: u32) {
        let g = self.g;
        let w = &g.answers().terms;
        let about = |clause: &Term| {
            let mut about = g.subject(*clause);
            // `impl A<B: C>` says something of an associated type.
            while matches!(w.kind(about), Kind::Assoc(_)) {
                about = w.children(about)[0]
            }
            about
        };
        let mut all: Vec<Term> = said.clauses.iter().map(about).chain(said.relaxed.iter().copied()).collect();
        all.sort();
        all.dedup();
        for term in all {
            let Kind::Opaque(id) = w.kind(term) else { continue };
            let clauses: Vec<Term> = said.clauses.iter().filter(|clause| about(clause) == term).copied().collect();
            let (bounds, needs) = (self.bounds(&clauses, kinds, at), self.bounds(needs, kinds, at));
            let x = g.atys.at(ATyId::at(id.0));
            (x.b0, x.nb) = (g.bounds.extend(&bounds), bounds.len() as u32);
            (x.w0, x.nw) = (g.bounds.extend(&needs), needs.len() as u32);
            x.has_size = !said.relaxed.contains(&term);
        }
    }
    /// The type of a constant or static, whose `:` is at its token.
    pub fn const_type(&mut self, c: ConstId) -> Ty {
        let x = &self.g.consts[c];
        let header = read_or_fail(self.reader.around_const(c));
        self.type_at(&header, x.module, x.tok + 1)
    }
    /// Reads the text of the signature of a fn, for who enters it into its row later. Several threads may do that, so it
    /// changes no row: what asks for one that is not there yet is put off, and so is what is wrong with all of it.
    pub fn read_signature(&mut self, f: FnId) {
        if !Self::has_no_text(&self.g.fns[f]) {
            let _ = guard(|| without_constants(|| _ = self.g.signature_by(f, &mut self.reader)));
        }
    }
    /// The program begins with it, or nobody can call it.
    fn has_no_text(fun: &Func) -> bool {
        matches!(fun.code.get(), FnCode::Start(_) | FnCode::Lost)
    }
    /// Enters what the signature of a fn says into its row, and all opaque types in its result.
    pub fn signature(&mut self, f: FnId) {
        let g = self.g;
        let fun = g.fns.at(f);
        if Self::has_no_text(fun) {
            fun.params = List::EMPTY;
            return;
        }
        let of_trait = fun.of_trait();
        // Those of a signature that is read again are there already.
        self.opaques_of_result(f);
        let opaques: Vec<ATyId> = std::iter::successors(fun.opaques.get(), |it| g.atys[*it].before()).collect();
        let read = g.signature_by(f, &mut self.reader);
        let none = Header::default();
        let around = g.header_around(f).unwrap_or(&none);
        let (header, kinds) = (&read.header, &read.header.kinds);
        let types = self.tuple(&mut Types::new(g, kinds), g.answers().terms.children(read.pointer), fun.sig);
        let (ret, params) = types.split_last().expect("the result comes last");
        let count = |kinds: &[ParamKind]| kinds.iter().filter(|kind| **kind != ParamKind::Lifetime).count() as u16;
        (fun.nig, fun.np, fun.anon) = (count(&around.kinds), count(kinds), read.unnamed != 0);
        (fun.params, fun.ret, fun.has_self) = (g.add_list(params), *ret, read.has_self);
        fun.vari = matches!(g.answers().terms.kind(read.pointer), Kind::FnPointer(how, _) if how.variadic);
        let own = self.bounds(&header.clauses[read.outer..], kinds, fun.sig);
        let asks_size = |clause: &Term| self.param_with(*clause, &[La::TSIZED], kinds) == Some(0);
        fun.sized = of_trait.is_some()
            && (header.clauses[read.outer..].iter().any(asks_size) || g.asks_size(t::PARAM0, &own));
        if !own.is_empty() {
            let mut all = g.bounds.slice(fun.b0, fun.nb as usize).to_vec();
            all.extend(own);
            (fun.b0, fun.nb) = (g.bounds.extend(&all), all.len() as u16);
        }
        if let Some(me) = params.first().filter(|_| read.names_type_of_self && read.has_self) {
            let is_plain = *me == fun.self_ty || g.deref(*me).1 == fun.self_ty && g.deref(*me).0 <= MUTREF;
            if !is_plain {
                g.mark(fun.name, ODD);
                g.odds.lock().unwrap().push((fun.sig + 1, *me, fun.self_ty));
            }
        }
        self.enter_opaques(f, read, of_trait, &opaques);
        g.note_life(LifeIn::Fn, f.row());
    }
    /// Makes the rows of the opaque types of a fn, unless they are there.
    pub fn opaques_of_result(&mut self, f: FnId) {
        let fun = &self.g.fns[f];
        if !self.g.opaques_made.peek() && fun.opaques.is_none() && !Self::has_no_text(fun) {
            self.make_opaques(f)
        }
    }
    /// The rows of the opaque types of a fn: one for each `impl` in its result, and one for the future of an
    /// `async fn`. In a trait only a body has some.
    pub(super) fn make_opaques(&mut self, f: FnId) {
        let g = self.g;
        let fun = g.fns.at(f);
        if !fun.has_body() {
            return;
        }
        let mut places = read_or_fail(self.reader.impls_in_result(f));
        places.extend(Some(fun.sig).filter(|_| fun.asyn));
        for tok in places {
            let it = g.atys.add(AType::opaque(fun.opaques, Giver::Fn(f), tok, StandsBits::RESULT));
            fun.opaques = Some(it).into();
        }
    }
    fn enter_opaques(&self, f: FnId, read: &declared::Signature, of_trait: Option<TraitId>, own: &[ATyId]) {
        let g = self.g;
        let w = &g.answers().terms;
        let kinds = &read.header.kinds;
        let (fun, clauses) = (&g.fns[f], &read.of_opaques.clauses);
        let about = |clause: Term| {
            let inside = Terms::new(w).inside_for(clause);
            let mut first = w.children(inside)[0];
            if w.kind(inside) == Kind::Equal {
                first = w.children(first)[0]
            }
            // `impl A<B: C>` says something of an associated type.
            while let Kind::Assoc(id) = w.kind(first) {
                if g.atys[ATyId::at(id.0)].name == s::IMPL {
                    break;
                }
                first = w.children(first)[0]
            }
            first
        };
        // Those that the signature names: opaque types of the fn, or associated types of its trait.
        let mut named: Vec<Term> = clauses.iter().map(|clause| about(*clause)).collect();
        named.extend(read.of_opaques.relaxed.iter().copied());
        named.sort();
        named.dedup();
        let row_of = |term: Term| match w.kind(term) {
            Kind::Opaque(id) => Some(ATyId::at(id.0)),
            Kind::Assoc(id) => Some(ATyId::at(id.0)),
            _ => None,
        };
        let enter = |term: Term, bounds: Vec<Bound>| {
            let Some(it) = row_of(term) else { return };
            let x = g.atys.at(it);
            let asks_size = |bound: &Bound| bound.tr.as_trait().is_some_and(|tr| g.traits[tr].is(La::TSIZED));
            let is_relaxed = read.of_opaques.relaxed.contains(&term) && !bounds.iter().any(asks_size);
            (x.b0, x.nb) = (g.bounds.extend(&bounds), bounds.len() as u32);
            (x.has_size, x.rlx) = (!is_relaxed, is_relaxed && of_trait.is_some());
            if of_trait.is_some() {
                x.np = (fun.np - fun.nig) as u32
            }
            // What the body of a trait's fn defines is a type of its own, of which the same is said.
            let tok = x.tok;
            let Some(body) = own.iter().copied().find(|own| of_trait.is_some() && g.atys[*own].tok == tok) else {
                return;
            };
            g.atys.at(it).defines = Some(body).into();
            let args: Vec<Ty> = (0..fun.np as u32).map(Ty::param).collect();
            let itself = g.intern(Tk::Proj(body, g.intern_tuple(&args)));
            let of_trait = self.ty(term, kinds, tok);
            let bounds: Vec<Bound> =
                bounds.iter().map(|bound| Bound { args: g.swap(bound.args, of_trait, itself), ..*bound }).collect();
            let y = g.atys.at(body);
            (y.b0, y.nb, y.has_size) = (g.bounds.extend(&bounds), bounds.len() as u32, !is_relaxed);
        };
        for term in named {
            let of_it = clauses.iter().filter(|clause| about(**clause) == term).copied().collect::<Vec<_>>();
            enter(term, self.bounds(&of_it, kinds, fun.sig));
        }
        // The future gives what stands in the text.
        if let Some(gives) = read.gives {
            let future = *w.children(read.pointer).last().expect("the result comes last");
            let Some(tr) = g.lang_trait(G::flow_tr(g.flow_of(fun))) else {
                fail(fun.sig, "unsupported: async without the traits of core")
            };
            let (me, gives) = (self.ty(future, kinds, fun.sig), self.ty(gives, kinds, fun.sig));
            let output = Bound { tr: Asks::item(g.traits[tr].t0), args: g.intern_tuple(&[me, gives]) };
            enter(future, vec![Bound { tr: tr.into(), args: me }, output]);
        }
    }
}

#[cold]
fn not_told(why: types::NoType, at: u32) -> ! {
    CompileError::not_yet(at, &format!("a type in a declaration ({why:?})")).raise()
}
impl G {
    /// What parameter `n` of an item is if it is left out, after these arguments; both as today's rows have them.
    /// `None`: nothing says it, or that has an error.
    pub fn default_in_rows(&self, of: Defaults, n: u32, before: &[Ty]) -> Option<Ty> {
        let default = || {
            let kinds = &self.listed_generics(of).kinds;
            let default = Door::default_of(self, of, params::number_among(kinds, n))?;
            let ty = Types::new(self, kinds).of(default.erased, &mut |ty| ty).ok()?;
            Some(self.subst(ty, before))
        };
        crate::fail::unless_wrong(default).flatten()
    }
    /// An associated type, as far as it can be told from the impls that are known by now.
    pub fn settled(&self, ty: Ty) -> Ty {
        // A bound that never holds may name what nobody has: `where &'a S: Trait`.
        let known = || self.subst(ty, &crate::types::params(t::params()));
        match crate::fail::guard(known) {
            Ok(settled) => settled,
            // That is a gap of ours, and nothing about the bound.
            Err(error) if error.is_not_yet => error.raise(),
            Err(_) => ty,
        }
    }
}
impl AType {
    /// The row of an opaque type; what is said of it comes later. `before`: see `AType::before`.
    pub fn opaque(before: Maybe<ATyId>, of: Giver, tok: u32, stands: StandsBits) -> AType {
        AType {
            name: before.bits(),
            of: Told::new(of.into()),
            tok,
            b0: BoundId::default(),
            nb: 0,
            hid: Told::new(None),
            defines: Maybe::NONE,
            end: Told::new(None),
            gt: 0,
            np: 0,
            w0: BoundId::default(),
            nw: 0,
            rlx: false,
            sized: false,
            has_size: true,
            stands,
            alias: Maybe::NONE,
        }
    }
}
