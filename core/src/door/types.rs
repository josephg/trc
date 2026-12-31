//! Terms of the solver as today's types: the way back from `terms`. Lifetimes are gone in both, and `for<..>` in types.
use super::*;
use crate::builtin::is_fn_trait;
use crate::fx::slots::RET;
use rustc_hash::FxHashMap;
use derust_traits::term::Flags;

/// Why a term is no type of today.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoType {
    /// It belongs to a body in which it stayed open.
    Open,
    /// Nobody has said which type this closure has.
    Closure,
    /// A coroutine, a type of another language, something that is no type at all.
    Kind,
    /// A constant argument that is no plain number.
    Constant,
    /// A pointer to a fn or an object that perhaps binds a lifetime of something opaque or associated. The terms don't
    /// say which it binds, and `for<'a> fn(&'a T)` and `fn(&'static T)` are two
    /// types: see slots.rs.
    Binder,
}

/// Few items have more types than fit in a table for so many.
const FEW: usize = 14;

/// The types of one body. It keeps what terms came to.
pub struct Types<'g> {
    g: &'g G,
    /// Those of its closures and coroutines.
    pub closures: FxHashMap<ids::ClosureId, Ty>,
    known: FxHashMap<Term, Ty>,
    /// Whether the parts of a pointer or object are made, which is settled as a whole.
    is_within_marked: bool,
    /// The parameters of the body's item.
    params: Box<[ParamKind]>,
}
impl<'g> Types<'g> {
    /// `params`: those of the item in whose terms the types are.
    pub fn new(g: &'g G, params: &[ParamKind]) -> Self {
        Types {
            g,
            closures: FxHashMap::default(),
            known: FxHashMap::with_capacity_and_hasher(FEW, Default::default()),
            is_within_marked: false,
            params: params.into(),
        }
    }
    /// `settle` gets each associated type as it is written, and says what it is.
    pub fn of(&mut self, term: Term, settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Ty, NoType> {
        if term.is_local() {
            return Err(NoType::Open);
        }
        if let Some(ty) = self.known.get(&term) {
            return Ok(*ty);
        }
        let ty = self.make(term, settle)?;
        self.known.insert(term, ty);
        Ok(ty)
    }
    /// Those of them that are no lifetimes.
    pub fn all(&mut self, terms: &[Term], settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Vec<Ty>, NoType> {
        let w = &self.g.answers().terms;
        let is_type = |t: &&Term| t.is_local() || !w.kind(**t).is_lifetime();
        terms.iter().filter(is_type).map(|t| self.of(*t, settle)).collect()
    }
    fn make(&mut self, term: Term, settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Ty, NoType> {
        let w = &self.g.answers().terms;
        let is_marked = matches!(w.kind(term), Kind::FnPointer(..) | Kind::Dyn);
        if is_marked && !self.is_within_marked && w.has(term, Flags::ASSOC) {
            // Its mark counts the places of what the text says: so it is made of that, and settled as a whole.
            let known = std::mem::take(&mut self.known);
            self.is_within_marked = true;
            let ty = self.make_of_parts(term, &mut |ty| ty);
            self.is_within_marked = false;
            self.known = known;
            return Ok(settle(ty?));
        }
        self.make_of_parts(term, settle)
    }
    fn make_of_parts(&mut self, term: Term, settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Ty, NoType> {
        let g = self.g;
        let w = &g.answers().terms;
        let kids = w.children(term);
        Ok(match w.kind(term) {
            Kind::Primitive(p) => type_of(p),
            Kind::Param(n) => {
                let number = params::number_in_rows(&self.params, n);
                if number >= t::params() {
                    t::one_more(number)
                }
                Ty::param(number)
            }
            // The rows have no type for that. Nobody makes anything of them then.
            Kind::Error if g.broken.peek() => t::NEVER,
            // `()` is a type of its own. An empty list of arguments is not that.
            Kind::Tuple if kids.is_empty() => t::UNIT,
            Kind::Tuple => g.intern_tuple(&self.all(kids, settle)?),
            Kind::Array => {
                let [of, len] = self.pair(kids, settle)?;
                g.array(of, len)
            }
            Kind::Slice => g.intern(Tk::Slice(self.of(kids[0], settle)?)),
            Kind::Ref(how) => {
                let to = self.of(kids[1], settle)?;
                g.ptr_to(to, if how == Mutability::Mut { MUTREF } else { REF })
            }
            Kind::Pointer(how) => {
                let to = self.of(kids[0], settle)?;
                g.ptr_to(to, if how == Mutability::Mut { MPTR } else { CPTR })
            }
            Kind::Adt(id) => {
                let (a, args) = (AdtId::at(id.0), self.all(kids, settle)?);
                if args.is_empty() {
                    g.adts[a].ty
                } else {
                    g.intern_app(a, &args)
                }
            }
            Kind::Function(id) => {
                let args = self.all(kids, settle)?;
                g.intern(Tk::FnDef(g.fn_of_number(id), g.intern_tuple(&args)))
            }
            Kind::FnPointer(header, _) => {
                let mut l = self.all(kids, settle)?;
                let last = kids.len() as u32 - 1;
                let numbered = kids.iter().zip(0..).map(|(kid, n)| (if n == last { RET } else { n }, *kid));
                let mark = self.mark(numbered)?;
                let marks = terms::marks_of(header, &w.text_of(header.abi));
                l.extend(std::iter::repeat_n(t::CABI, marks as usize));
                g.intern(Tk::FnPtr(g.intern_tuple(&l), mark))
            }
            Kind::Closure(id) if let Some(row) = numbers::row_of_closure(id) => {
                self.closure_of_row(row, &kids[..kids.len() - 3], settle)?
            }
            Kind::AsyncClosure(id) if let Some(row) = numbers::row_of_closure(ids::ClosureId(id.0)) => {
                self.closure_of_row(row, &kids[..kids.len() - 4], settle)?
            }
            Kind::Closure(ids::ClosureId(id)) | Kind::AsyncClosure(ids::AsyncClosureId(id)) => {
                *self.closures.get(&ids::ClosureId(id)).ok_or(NoType::Closure)?
            }
            Kind::Coroutine(id) => match numbers::row_of_coroutine(id) {
                Some(row) => self.closure_of_row(row, &kids[..kids.len() - 5], settle)?,
                // It has a number as closures have one.
                None => *self.closures.get(&ids::ClosureId(id.0)).ok_or(NoType::Closure)?,
            },
            Kind::Assoc(id) => {
                let args = self.all(kids, settle)?;
                let ty = settle(self.assoc(ATyId::at(id.0), &args));
                if ty.is_local() {
                    return Err(NoType::Open);
                }
                ty
            }
            Kind::Opaque(id) => {
                let args = self.all(kids, settle)?;
                g.intern(Tk::Proj(ATyId::at(id.0), g.intern_tuple(&args)))
            }
            Kind::Value(text) => {
                let of = self.of(kids[0], settle)?;
                self.constant(of, &w.text_of(text)).ok_or(NoType::Constant)?
            }
            Kind::Pattern(text) => {
                let of = self.of(kids[0], settle)?;
                let text = w.text_of(text);
                let ends = text.split_once('-').ok_or(NoType::Constant)?;
                let end = |text| u128::from_str_radix(text, 16).map_err(|_| NoType::Constant);
                let args = [of, g.val128(t::U128, end(ends.0)?), g.val128(t::U128, end(ends.1)?)];
                g.intern_app(g.lang_adt(La::PATTERN), &args)
            }
            Kind::Dyn => self.dyn_type(kids, settle)?,
            _ => return Err(NoType::Kind),
        })
    }
    /// One of another crate, in a fn with these arguments.
    fn closure_of_row(&mut self, row: CloId, around: &[Term], settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Ty, NoType> {
        let args = self.all(around, settle)?;
        let args = if args.is_empty() {
            t::UNIT
        } else {
            self.g.intern_tuple(&args)
        };
        Ok(self.g.intern(Tk::Closure(row, args)))
    }
    fn pair(&mut self, kids: &[Term], settle: &mut dyn FnMut(Ty) -> Ty) -> Result<[Ty; 2], NoType> {
        Ok([self.of(kids[0], settle)?, self.of(kids[1], settle)?])
    }
    /// `<args[0] as Trait<args[1..]>>::Name<..>`
    fn assoc(&self, it: ATyId, args: &[Ty]) -> Ty {
        let g = self.g;
        let (of, own) = args.split_at(g.traits[g.trait_of(it)].np as usize);
        let of = g.on_self(of[0], &of[1..]);
        let args = if g.atys[it].np == 0 {
            of
        } else {
            g.intern_tuple(&[of, g.intern_tuple(own)])
        };
        g.intern(Tk::Proj(it, args))
    }
    /// The bits of a constant in base 16, and of how many bytes: see `G::term`.
    fn constant(&self, of: Ty, text: &str) -> Option<Ty> {
        let (bits, bytes) = text.split_once('/')?;
        let bits = u128::from_str_radix(bits, 16).ok()?;
        if crate::fx::wide::is_wide(of) {
            return Some(self.g.val128(of, bits));
        }
        let unused = 64 - 8 * bytes.parse::<u32>().ok()?;
        let value = bits as i64;
        Some(self.g.val(
            of,
            if is_signed(of) {
                value << unused >> unused
            } else {
                value
            },
        ))
    }
    fn dyn_type(&mut self, parts: &[Term], settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Ty, NoType> {
        let g = self.g;
        let w = &g.answers().terms;
        let (mut main, mut args, mut items, mut values, mut autos) = (None, vec![], vec![], vec![], vec![]);
        // What a mark counts, in its order.
        let mut marked = vec![];
        for part in parts {
            let kids = w.children(*part);
            match w.kind(*part) {
                Kind::DynTrait(id, _) => {
                    main = Some(TraitId::at(id.0));
                    args = self.all(kids, settle)?;
                    match kids {
                        [inputs] if is_fn_trait(TraitId::at(id.0)) => {
                            marked.extend((0..).zip(w.children(*inputs).iter().copied()))
                        }
                        _ => marked.extend(kids.iter().map(|kid| (0, *kid))),
                    }
                }
                Kind::DynAssoc(id, _) => {
                    let is_output = main.is_some_and(|tr| is_fn_trait(tr));
                    marked.push((if is_output { RET } else { 0 }, *kids.last().expect("the value comes last")));
                    items.push(ATyId::at(id.0));
                    values.push(self.of(*kids.last().expect("the value comes last"), settle)?);
                }
                Kind::DynAuto(id) => autos.push(TraitId::at(id.0)),
                _ => {}
            }
        }
        args.append(&mut values);
        let mark = self.mark(marked.into_iter())?;
        Ok(g.intern(Tk::Dyn(g.mkshape(main, &items, &autos), g.intern_tuple(&args), mark)))
    }
    /// The mark of a fn pointer or object: which places in these parts, each with today's number for it, have a
    /// lifetime that it binds. Parts of one number stand one behind the other. Lifetimes of an object's trait are
    /// parts, too.
    fn mark(&self, parts: impl Iterator<Item = (u32, Term)>) -> Result<Ty, NoType> {
        let (mut marks, mut order) = (vec![], vec![]);
        let (mut part, mut at) = (0, 0);
        let mut found = vec![];
        for (number, term) in parts {
            if number != part {
                (part, at) = (number, 0);
            }
            found.clear();
            self.places(term, 0, &mut found)?;
            for (n, which) in (0..).zip(&found) {
                let Some(which) = which else { continue };
                // Counted in the order in which they turn up, whatever a `for<..>` says.
                let known = order.iter().position(|other| other == which);
                let life = known.unwrap_or_else(|| {
                    order.push(*which);
                    order.len() - 1
                });
                marks.push((number, at + n, life as u32));
            }
            at += found.len() as u32;
        }
        Ok(self.g.mkmark(&mut marks))
    }
    /// All places for a lifetime in a type, in the order of `G::opened`: which one of the binder it is that is `depth`
    /// further out, if it is one of that.
    fn places(&self, term: Term, depth: u16, out: &mut Vec<Option<u16>>) -> Result<(), NoType> {
        let g = self.g;
        let w = &g.answers().terms;
        let kids = w.children(term);
        let which = |lifetime: Term| match w.kind(lifetime) {
            Kind::Bound(outwards, which) if outwards == depth => Some(which),
            _ => None,
        };
        match w.kind(term) {
            kind if kind.is_lifetime() => out.push(which(term)),
            Kind::Ref(_) => {
                out.push(which(kids[0]));
                self.places(kids[1], depth, out)?
            }
            Kind::Adt(_) => {
                for kid in kids {
                    self.places(*kid, depth, out)?
                }
            }
            Kind::Tuple | Kind::Slice | Kind::Pointer(_) => {
                for kid in kids {
                    self.places(*kid, depth, out)?
                }
            }
            Kind::Array => self.places(kids[0], depth, out)?,
            Kind::FnPointer(..) => {
                for kid in kids {
                    self.places(*kid, depth + 1, out)?
                }
            }
            Kind::Dyn => {
                out.push(which(kids[0]));
                for part in &kids[1..] {
                    let kids = w.children(*part);
                    match w.kind(*part) {
                        Kind::DynTrait(..) => {
                            for kid in kids {
                                self.places(*kid, depth + 1, out)?
                            }
                        }
                        Kind::DynAssoc(..) => {
                            self.places(*kids.last().expect("the value comes last"), depth + 1, out)?
                        }
                        _ => {}
                    }
                }
            }
            // Its own lifetimes come first, then those of its trait, then what is in its types.
            Kind::Assoc(id) if !g.is_hidden(ATyId::at(id.0)) => {
                let lifetimes: Vec<Term> = kids.iter().copied().filter(|kid| w.kind(*kid).is_lifetime()).collect();
                let count = g.trait_life_count(ATyId::at(id.0)) as usize;
                let (of_trait, own) = lifetimes.split_at(count.min(lifetimes.len()));
                out.extend(own.iter().chain(of_trait).map(|lifetime| which(*lifetime)));
                for kid in kids.iter().filter(|kid| !w.kind(**kid).is_lifetime()) {
                    self.places(*kid, depth, out)?
                }
            }
            // The terms do not say yet which lifetimes these have.
            Kind::Assoc(_) | Kind::Opaque(_) => {
                let slots = self.known.get(&term).map(|ty| g.life_slots(*ty));
                match slots {
                    Some(0) => {}
                    // None of them is bound outside of it.
                    Some(slots) if !w.is_open(term) => out.extend(std::iter::repeat_n(None, slots as usize)),
                    _ => return Err(NoType::Binder),
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl G {
    pub fn fn_of_number(&self, id: ids::FnId) -> FnId {
        match self.fn_row(id) {
            FnRow::Fn(f) => f,
            FnRow::Constructor(a, None) => self.ctor_fn(mkdef(d::CTOR, a.bits())),
            FnRow::Constructor(_, Some(v)) => self.ctor_fn(v.def()),
        }
    }
}
