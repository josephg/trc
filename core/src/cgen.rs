//! Const generics: `const N: T` in parameter lists, constants as generic arguments, lengths of arrays that depend on
//! them. A constant argument is the type `Tk::Val`, so that it is inferred, substituted and compared as types are; a
//! parameter is `Tk::Param` as others are. Only an array type looks into them: see `Len`.
use super::*;
use crate::ceval::{Around, TypeParam};

/// In place of the type of a const parameter, in `Fx::psc` and `cpars`: this one stands for a type.
pub(super) const NO_CONST: Ty = t::UNIT;



impl Fx<'_> {
    /// A constant without a name is read, in the scope of what is around it.
    pub fn enter_around(&mut self, around: &Around) {
        (self.self_ty, self.own, self.owna) = (around.self_ty, around.own, around.owna);
        self.name_types(around.params);
        self.env.extend(around.bounds);
        self.used |= !around.bounds.is_empty();
    }
    fn name_types(&mut self, params: &[TypeParam]) {
        self.psc.extend(params.iter().map(|x| (x.name, x.ty, NO_CONST)));
    }
}
