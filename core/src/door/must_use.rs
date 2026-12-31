//! What a statement gives and nothing takes: does its type say that it should be used, or the fn that gave it? rustc has
//! this in `rustc_lint::unused::must_use`.
use super::*;
use crate::stability::{def_at, item_attr};

impl G {
    /// The words for a value of this type that a statement gives; `of`: the fn that it comes from.
    /// Whether `by` gives a pointer into the memory that a value of this type owns: the name of the type then. rustc:
    /// `#[lint::as_ptr]` and `owns_allocation`.
    pub fn pointer_into(&self, ty: Term, by: ids::FnId) -> Option<String> {
        let FnRow::Fn(f) = self.fn_row(by) else { return None };
        if ty.is_local() || f >= self.base.fns {
            return None;
        }
        crate::stability::item_attr_path(self, self.fn_word(&self.fns[f])?, "as_ptr")?;
        let name_of = |ty: Term| match self.terms.kind(ty) {
            Kind::Adt(id) if AdtId::at(id.0) < self.base.adts => self.name(self.adts[AdtId::at(id.0)].name),
            Kind::Array => "[]",
            Kind::Slice => "[",
            Kind::Primitive(Primitive::Str) => "str",
            _ => "",
        };
        let mut owner = ty;
        let mut is_boxed = false;
        while name_of(owner) == "Box" {
            (owner, is_boxed) = (self.terms.children(owner)[0], true)
        }
        let owns = match name_of(owner) {
            "String" | "MaybeUninit" | "UnsafeCell" | "CString" | "Vec" | "Cell" | "SyncUnsafeCell" | "[]" => true,
            "[" | "str" | "CStr" => is_boxed,
            _ => false,
        };
        owns.then(|| crate::door::erased::Eraser::new(self).of(ty, &mut |ty| ty).ok().map(|ty| self.tyname(ty)))?
    }
    /// Is `by` the `clone` or `deref` of core, so that this `&T` is all that comes of a `&&T`?
    pub fn gives_reference(&self, ty: Term, by: ids::FnId) -> Option<String> {
        let FnRow::Fn(f) = self.fn_row(by) else { return None };
        let (name, instead) = match self.name(self.fns[f].name) {
            "clone" if self.fns[f].of_trait() == Some(CLONE) => ("clone", "cloning"),
            "deref" if f < self.base.fns => ("deref", "dereferencing"),
            _ => return None,
        };
        let ty = crate::door::erased::Eraser::new(self).of(ty, &mut |ty| ty).ok()?;
        Some(format!(
            "using `.{name}()` on a double reference, which returns `{}` instead of {instead} the inner type",
            self.tyname(ty)
        ))
    }
    pub fn unused_value(&self, ty: Term, of: Option<ids::FnId>) -> Option<String> {
        let of_type = self.unused_type(ty, 0);
        let of_fn = || {
            let FnRow::Fn(f) = self.fn_row(of?) else { return None };
            self.is_must_use(f.def()).then(|| format!("return value of `{}`", self.name(self.fns[f].name)))
        };
        of_type.or_else(of_fn).map(|what| format!("unused {what} that must be used"))
    }
    fn unused_type(&self, ty: Term, depth: u32) -> Option<String> {
        if ty.is_local() || depth > 8 {
            return None;
        }
        let w = &self.terms;
        let parts = w.children(ty);
        match w.kind(ty) {
            Kind::Adt(id) => {
                let a = AdtId::at(id.0);
                if self.is_lang(a, La::BOX) {
                    return self.unused_type(parts[0], depth + 1).map(|inner| format!("boxed {inner}"));
                }
                // `Result<(), !>` has nothing to look at.
                let is_empty = |term: &Term| w.kind(*term) == Kind::Primitive(Primitive::Never);
                if parts.last().is_some_and(is_empty) {
                    return None;
                }
                self.is_must_use(self.adts[a].ty.def()).then(|| format!("`{}`", self.name(self.adts[a].name)))
            }
            Kind::Tuple => parts.iter().enumerate().find_map(|(n, part)| {
                self.unused_type(*part, depth + 1).map(|inner| format!("{inner} in tuple element {n}"))
            }),
            Kind::Array => self.unused_type(parts[0], depth + 1).map(|inner| format!("array of {inner}")),
            Kind::Opaque(id) => {
                let bounds = si::Items::opaque(self, id)?.bounds.iter();
                bounds.filter_map(|bound| self.trait_must_use(bound.erased)).next()
            }
            Kind::Dyn => parts[1..].iter().find_map(|part| match w.kind(*part) {
                Kind::DynTrait(id, _) => self.trait_named(id).map(|name| format!("trait object of `{name}`")),
                _ => None,
            }),
            Kind::Closure(_) => Some("closure".into()),
            Kind::Coroutine(_) => Some("implementer of `Future`".into()),
            _ => None,
        }
    }
    fn trait_must_use(&self, bound: Term) -> Option<String> {
        match self.terms.kind(bound) {
            Kind::Trait(id) => self.trait_named(id).map(|name| format!("implementer of `{name}`")),
            _ => None,
        }
    }
    /// Its name, if a trait says so.
    fn trait_named(&self, id: ids::TraitId) -> Option<String> {
        let tr = TraitId::at(id.0);
        self.is_must_use(mkdef(d::TRAIT, tr.bits())).then(|| self.name(self.traits[tr].name).to_string())
    }
    fn is_must_use(&self, x: Def) -> bool {
        *self.answers().must_use.get(x, || def_at(self, x).is_some_and(|q| item_attr(self, q, "must_use").is_some()))
    }
}
