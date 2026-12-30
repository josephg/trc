//! What a body does that is allowed, but that rustc tells of: found where the construct is read, and looked at when all
//! types are known.
use crate::check::Check;
use crate::door::Door;
use crate::items::{AdtId, Shape};
use crate::token::{Symbol, Tok};
use crate::types::{Ty, TyKind};
use derust_traits::term::Primitive;

/// What was found, for whoever has the words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lint {
    /// A number that its type can't have; the name of that.
    NumberTooLarge(&'static str),
    /// `Name` in a pattern takes everything, and the type has a variant of this name.
    NamedLikeVariant(AdtId, u32),
}

/// A number whose type may be too small for it, with its place in the text.
#[derive(Clone, Copy, Debug)]
pub struct Large {
    pub ty: Ty,
    pub is: Number,
    /// `-` stands before it.
    pub is_negative: bool,
    pub at: u32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Number {
    Int(u128),
    /// By its text.
    Float(Symbol),
}
impl Number {
    /// Does it fit each type?
    pub fn is_small(self) -> bool {
        matches!(self, Number::Int(0..=127))
    }
}
/// A name in a pattern that begins like that of a variant, and the type of what it takes.
#[derive(Clone, Copy, Debug)]
pub struct NamedInPattern {
    pub ty: Ty,
    pub name: Tok,
}

/// What of a body is still to be looked at, and what was found: the place in the text.
#[derive(Default)]
pub struct Lints {
    pub large: Vec<Large>,
    pub names: Vec<NamedInPattern>,
    pub found: Vec<(Lint, u32)>,
}
impl Lints {
    pub fn clear(&mut self) {
        let Lints { large, names, found } = self;
        large.clear();
        names.clear();
        found.clear();
    }
}

impl<W: Door> Check<'_, '_, W> {
    /// Notes a number that not every type can have.
    pub fn note_number(&mut self, ty: Ty, is: Number, is_negative: bool, at: u32) {
        if !is.is_small() {
            self.s.lints.large.push(Large { ty, is, is_negative, at })
        }
    }
    pub fn note_name(&mut self, ty: Ty, name: Tok) {
        if self.sol.door.text(name.sym).starts_with(|c: char| c.is_uppercase()) {
            self.s.lints.names.push(NamedInPattern { ty, name })
        }
    }
    pub fn look_at_lints(&mut self) {
        for large in std::mem::take(&mut self.s.lints.large) {
            if let Some(ty) = self.is_too_large(large) {
                self.s.lints.found.push((Lint::NumberTooLarge(ty), large.at))
            }
        }
        for NamedInPattern { ty, name } in std::mem::take(&mut self.s.lints.names) {
            let mut ty = self.sol.ty.shallow(ty);
            while let TyKind::Ref { to, .. } = self.sol.ty.kind(ty) {
                ty = self.sol.ty.shallow(to)
            }
            let TyKind::Adt(adt, _) = self.sol.ty.kind(ty) else { continue };
            let row = self.sol.adt(adt);
            let is_it = |v: &crate::items::Variant| v.name == name.sym && v.shape == Shape::Unit;
            if let Some(n) = row.variants.iter().position(is_it).filter(|_| row.is_enum) {
                self.s.lints.found.push((Lint::NamedLikeVariant(adt, n as u32), name.at))
            }
        }
    }
    /// The name of its type, if that can't have it.
    fn is_too_large(&self, Large { ty, is, is_negative, .. }: Large) -> Option<&'static str> {
        match is {
            Number::Int(n) => {
                let TyKind::Int(int) = self.sol.ty.kind(ty) else { return None };
                let largest = if int.signed() {
                    (1 << (int.bits() - 1)) - u128::from(!is_negative)
                } else {
                    u128::MAX >> (128 - int.bits())
                };
                (n > largest).then(|| int.name())
            }
            Number::Float(text) => {
                let digits: String = self.sol.door.text(text).chars().filter(|c| *c != '_').collect();
                let is_endless = |of: Primitive| match of {
                    Primitive::F32 => digits.trim_end_matches("f32").parse::<f32>().is_ok_and(f32::is_infinite),
                    Primitive::F64 => digits.trim_end_matches("f64").parse::<f64>().is_ok_and(f64::is_infinite),
                    _ => false,
                };
                match self.sol.ty.kind(ty) {
                    TyKind::Float(of) if is_endless(of) => Some(of.name()),
                    _ => None,
                }
            }
        }
    }
}
