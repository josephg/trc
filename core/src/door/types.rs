//! Terms of the solver as today's types: the way back from `terms`. Lifetimes are gone in both, and `for<..>` in types.
use super::*;
use std::collections::HashMap;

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
    /// A pointer to a fn or an object with a place for a lifetime. The terms don't say whether it binds that one, and
    /// `for<'a> fn(&'a T)` and `fn(&'static T)` are two types: see slots.rs.
    Binder,
}

/// The types of one body. It keeps what terms came to.
pub struct Types<'g> {
    g: &'g G,
    /// Those of its closures.
    pub closures: HashMap<ids::ClosureId, Ty>,
    known: HashMap<Term, Ty>,
}
impl<'g> Types<'g> {
    pub fn new(g: &'g G) -> Self {
        Types { g, closures: HashMap::new(), known: HashMap::new() }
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
        // An object has one place for its own lifetime, which only what stands around it can bind.
        let own = match self.g.itself(ty) {
            Some(Tk::FnPtr(..)) => Some(0),
            Some(Tk::Dyn(..)) => Some(1),
            _ => None,
        };
        if own.is_some_and(|own| self.g.life_slots(ty) > own) {
            return Err(NoType::Binder);
        }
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
        let g = self.g;
        let w = &g.answers().terms;
        let kids = w.children(term);
        Ok(match w.kind(term) {
            Kind::Primitive(p) => type_of(p),
            Kind::Param(n) => Ty::param(n),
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
                let marks = terms::marks_of(header, &w.text_of(header.abi));
                l.extend(std::iter::repeat_n(t::CABI, marks as usize));
                g.intern(Tk::FnPtr(g.intern_tuple(&l), t::UNMARKED))
            }
            Kind::Closure(id) => *self.closures.get(&id).ok_or(NoType::Closure)?,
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
        for part in parts {
            let kids = w.children(*part);
            match w.kind(*part) {
                Kind::DynTrait(id, _) => {
                    main = Some(TraitId::at(id.0));
                    args = self.all(kids, settle)?;
                }
                Kind::DynAssoc(id, _) => {
                    items.push(ATyId::at(id.0));
                    values.push(self.of(*kids.last().expect("the value comes last"), settle)?);
                }
                Kind::DynAuto(id) => autos.push(TraitId::at(id.0)),
                _ => {}
            }
        }
        args.append(&mut values);
        Ok(g.intern(Tk::Dyn(g.mkshape(main, &items, &autos), g.intern_tuple(&args), t::UNMARKED)))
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
