//! What a body does that is allowed, but that rustc tells of: found where the construct is read, and looked at when all
//! types are known.
use crate::code::{Operand, Proj, View};
use crate::check::Check;
use crate::coerce::Method;
use crate::code::{Callee, LocalId, Op};
use crate::door::Door;
use crate::emit::{Is, Val};
use crate::items::{AdtId, FnId, Shape};
use crate::nodes::{Node, NodeId};
use crate::pat::PatId;
use crate::problem::Wrong;
use crate::solve::Tri;
use crate::token::{Kind, Literal, Symbol, Tok};
use crate::types::{Ty, TyKind};
use derust_traits::term::Primitive;

/// What was found, for whoever has the words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lint {
    /// A number that its type can't have; the name of that.
    NumberTooLarge(&'static str),
    /// `Name` in a pattern takes everything, and the type has a variant of this name.
    NamedLikeVariant(AdtId, u32),
    /// What this is, is never reached.
    Unreached(&'static str),
    /// A variable that nobody reads.
    Unread {
        name: Symbol,
        is_assigned: bool,
    },
    /// The arms before it take all that this pattern does.
    UnreachedPattern,
    /// The pattern of an `if let` or the like fits whatever comes: what it is, in words.
    Irrefutable(&'static str),
    /// An `unsafe` block without need.
    NeedlessUnsafe,
    /// A statement gives a value of this type that nothing takes. `of`: the fn that gave it.
    Dropped {
        ty: Ty,
        of: Option<FnId>,
    },
    /// A statement that is only a name, and whether that ends the value.
    OnlyPath {
        drops: bool,
    },
    /// `let _ = value;`, which ends a value of this type.
    LetNothing(Ty),
    /// A reference to a `static mut`.
    StaticLent {
        mutable: bool,
    },
    /// `*` of `0 as *const T`, or of what this fn gives, which may be `null`. `ty`: the `T`.
    ThroughNull {
        ty: Ty,
        by: Option<FnId>,
    },
    /// `by`, a method called for a value of this type that ends with the statement, gives a raw pointer.
    PointerIntoTemporary {
        ty: Ty,
        by: FnId,
    },
    /// `clone` or `deref`, maybe, called for a `&&T`: it gives this, a `&T`.
    OnlyReference {
        ty: Ty,
        by: FnId,
    },
    /// Two ranges of a `match` have the same number at an end.
    RangesMeet,
    /// `0..10` and `11..`: nothing takes the 10. Is that the largest of its type?
    RangesApart {
        ty: Ty,
        is_last: bool,
    },
    /// A method that asks not to be called so gets a reference to what a raw pointer leads to.
    LentUnasked,
    /// The same of what an operator gives, by its name in the message.
    DroppedResult(&'static str),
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
    /// How long the search goes on whether an arm is reached.
    pub steps_left: u32,
    /// The same for whether a `match` covers all, where it is an error if none are left.
    pub cover_steps_left: u32,
    /// By variable: how often it is read, and assigned to as a whole.
    uses: Vec<Uses>,
    /// By the place of each `unsafe` block, whether something in it needs that.
    blocks: Vec<(u32, bool)>,
    /// The outermost one around what is walked now.
    pub block: Option<usize>,
    pub found: Vec<(Lint, u32)>,
}
impl Lints {
    pub fn clear(&mut self) {
        let Lints { large, names, steps_left: _, cover_steps_left: _, uses, blocks, block, found } = self;
        large.clear();
        names.clear();
        uses.clear();
        blocks.clear();
        *block = None;
        found.clear();
    }
}

#[derive(Clone, Copy, Default)]
struct Uses {
    read: u32,
    assigned: u32,
}
impl Lints {
    fn uses_of(&mut self, local: LocalId) -> &mut Uses {
        if self.uses.len() <= local.index() {
            self.uses.resize(local.index() + 1, Uses::default())
        }
        &mut self.uses[local.index()]
    }
    pub fn reads(&mut self, local: LocalId) {
        self.uses_of(local).read += 1
    }
    /// What was just taken for a use only puts something there, or takes it to somewhere.
    pub fn only_assigns(&mut self, local: LocalId) {
        let uses = self.uses_of(local);
        uses.read -= 1;
        uses.assigned += 1;
    }
    /// Something needs the `unsafe` around it.
    pub fn needs_unsafe(&mut self) {
        if let Some(n) = self.block {
            self.blocks[n].1 = true
        }
    }
    /// An `unsafe` block begins; what was around it comes back, for `end_unsafe`.
    pub fn begin_unsafe(&mut self, at: u32) -> Option<usize> {
        self.blocks.push((at, false));
        let around = self.block;
        // One within another is never needed.
        self.block = around.or(Some(self.blocks.len() - 1));
        around
    }
}

impl<W: Door> Check<'_, '_, W> {
    /// What `val`, a place, begins with, and the steps from there.
    fn root_of(&self, val: &Val) -> Option<(Operand, Vec<Proj>)> {
        match val.is {
            Is::Behind(op, _) => Some((op, vec![Proj::Deref])),
            Is::Place(pl) => {
                let steps = &self.s.out.projs[pl.from as usize..][..pl.len as usize];
                Some((self.s.holds[pl.local.index()], steps.to_vec()))
            }
            Is::Op(_) => None,
        }
    }
    /// `&val` at `at`, or what is lent like that by a method or a `ref`: is it a `static mut`, or a field of one? rustc:
    /// `static_mut_refs`.
    pub fn look_at_lent(&mut self, val: &Val, mutable: bool, at: u32) {
        if !val.place {
            return;
        }
        let Some((View::Const(of), steps)) = self.root_of(val).map(|(op, steps)| (op.view(), steps)) else {
            return;
        };
        let is_field = |step: &Proj| matches!(step, Proj::Field { .. });
        if steps.first() == Some(&Proj::Deref)
            && steps[1..].iter().all(is_field)
            && self.static_at(of) == Some(true)
        {
            self.note_lint(Lint::StaticLent { mutable }, at)
        }
    }
    /// The same for the receiver of `method`: does a `*` of a raw pointer lead there? rustc:
    /// `dangerous_implicit_autorefs`.
    pub fn look_at_receiver(&mut self, val: &Val, mutable: bool, method: FnId, at: u32) {
        self.look_at_lent(val, mutable, at);
        let is_raw = match val.is {
            Is::Behind(_, from) => matches!(self.sol.ty.kind(from), TyKind::Ptr { .. }),
            Is::Place(pl) => {
                let mut ty = self.s.out.locals[pl.local.index()].ty;
                let mut is_raw = false;
                for i in pl.from..pl.from + pl.len {
                    let step = self.s.out.projs[i as usize];
                    if step == Proj::Deref {
                        is_raw = matches!(self.sol.ty.kind(ty), TyKind::Ptr { .. })
                    }
                    ty = self.proj_ty(ty, step)
                }
                is_raw
            }
            Is::Op(_) => false,
        };
        if is_raw && self.sol.door.wants_no_autoref(method) {
            self.note_lint(Lint::LentUnasked, at)
        }
    }
    /// A method is called for a value of type `ty`, a `&&T`, and gives a `&T`.
    pub fn look_at_copied(&mut self, ty: Ty, found: Method, at: u32) {
        let (by, derefs) = (found.id, found.derefs);
        // `file.clone().write(..)`: only the `&File` was cloned, and is lent again.
        if let Some((by, at, ty)) = self.copied.take().filter(|_| found.auto.is_some()) {
            self.note_lint(Lint::OnlyReference { ty, by }, at)
        }
        let TyKind::Ref { to, .. } = self.sol.ty.kind(ty) else { return };
        let func = self.sol.func(by);
        let is_of_trait = matches!(func.container, crate::items::Container::Trait(_)) && func.params.len() == 1;
        if is_of_trait && derefs <= 1 && matches!(self.sol.ty.kind(to), TyKind::Ref { .. }) {
            let ty = self.sol.ty.closed(to);
            self.note_lint(Lint::OnlyReference { ty, by }, at)
        } else if is_of_trait && derefs == 0 && found.auto == Some(false) {
            self.copied = Some((by, at, self.sol.ty.closed(ty)))
        }
    }
    /// Ranges of a `match` on a number that overlap in one number only, or leave one out between them. rustc: `lint_overlapping_range_endpoints`,
    /// `non_contiguous_range_endpoints`.
    fn look_at_ranges(&mut self, arms: &[(PatId, bool)], ty: Ty) {
        if !matches!(self.sol.ty.kind(ty), TyKind::Int(_) | TyKind::Char) {
            return;
        }
        let ranges = self.ranges_of(arms, ty);
        let largest = self.largest(ty);
        for (n, (pat, (from, to), is_open)) in ranges.iter().enumerate() {
            let others = || ranges.iter().enumerate().filter(move |(other, _)| *other != n).map(|(_, range)| range.1);
            let meets = |old: &(PatId, (i128, i128), bool)| {
                let (first, last) = old.1;
                first < last && from < to && (last == *from || *to == first)
            };
            let at = self.s.pats[*pat].tok;
            if ranges[..n].iter().any(meets) {
                self.s.lints.found.push((Lint::RangesMeet, at))
            }
            if !is_open || *to >= largest {
                continue;
            }
            let gap = to + 1;
            if others().any(|(first, last)| first <= gap && gap <= last) {
                continue;
            }
            let is_last = gap == largest;
            if is_last || others().any(|(first, _)| first == gap + 1) {
                self.s.lints.found.push((Lint::RangesApart { ty, is_last }, at))
            }
        }
    }
    /// `*of`, a raw pointer that was read just now; before that there were so many callees. rustc: `DerefNullPtr`.
    pub fn look_at_pointer(&mut self, mut of: NodeId, pointer: Ty, callees: usize, at: u32) {
        let TyKind::Ptr { to: ty, .. } = self.sol.ty.kind(self.sol.ty.shallow(pointer)) else { return };
        let mut is_cast = false;
        let by = loop {
            match self.node(of) {
                Node::Group(inner) => of = inner,
                Node::Cast { of: inner, .. } => (of, is_cast) = (inner, true),
                Node::Literal if is_cast => {
                    let tok = self.s.tape.tok(self.first(of));
                    let is_number = !matches!(tok.kind, Kind::True | Kind::False);
                    match is_number.then(|| self.sol.door.literal_there(tok.sym)).as_deref() {
                        Some(Literal::Int(0, _)) => break None,
                        _ => return,
                    }
                }
                Node::Call { args, .. } if args.len() == 0 => match self.s.out.callees[callees..].last() {
                    Some(Callee::Fn { id, .. }) => break Some(*id),
                    _ => return,
                },
                _ => return,
            }
        };
        self.note_lint(Lint::ThroughNull { ty, by }, at)
    }
    pub fn note_lint(&mut self, lint: Lint, at: u32) {
        let at = self.s.tape.place(at);
        self.s.lints.found.push((lint, at))
    }
    /// What begins at `tok` is not reached if something before it never ends. That is told once. rustc:
    /// `warn_if_unreachable`.
    pub fn warn_unreached(&mut self, tok: u32, what: &'static str) {
        if self.s.f.diverges && !self.s.f.told_unreached {
            self.s.f.told_unreached = true;
            let at = self.place_of(tok);
            self.s.lints.found.push((Lint::Unreached(what), at));
        }
    }
    pub fn note_path(&mut self, val: &Val, tok: u32) {
        let drops = self.sol.drops(val.ty) != Tri::No;
        let at = self.place_of(tok);
        self.s.lints.found.push((Lint::OnlyPath { drops }, at))
    }
    /// Notes the value of a statement, which nothing takes.
    pub fn note_dropped(&mut self, val: &Val, result_of: Option<&'static str>, tok: u32) {
        let ty = self.sol.ty.shallow(val.ty);
        if matches!(self.sol.ty.kind(ty), TyKind::Never | TyKind::Error) || !self.s.f.live {
            return;
        }
        let at = self.place_of(tok);
        if let Some(what) = result_of {
            return self.s.lints.found.push((Lint::DroppedResult(what), at));
        }
        let of = match val.is {
            // `None` for what no instruction gave.
            Is::Op(op) => op.inst().and_then(|id| {
                let inst = self.s.f.code.insts[id.index()];
                match (inst.op == Op::Call).then(|| self.s.out.callees[inst.b as usize]) {
                    Some(Callee::Fn { id, .. }) => Some(id),
                    _ => None,
                }
            }),
            _ => None,
        };
        let is_plain = matches!(self.sol.ty.kind(ty), TyKind::Int(_) | TyKind::Bool | TyKind::Float(_) | TyKind::Char);
        if of.is_some() || !is_plain && ty != self.sol.ty.plain.unit {
            self.s.lints.found.push((Lint::Dropped { ty, of }, at))
        }
    }
    pub fn note_unreached_arms(&mut self, arms: &[(PatId, bool)], ty: Ty, is_there: bool) {
        let mut unreached = match arms.len() {
            0 | 1 => vec![],
            _ => self.unreached_arms(arms, ty, is_there),
        };
        for n in 0..arms.len() {
            if !unreached.contains(&arms[n].0) {
                unreached.extend(self.unreached_alternatives(arms, n, (ty, is_there)))
            }
        }
        self.look_at_ranges(arms, ty);
        for arm in unreached {
            let at = self.s.pats[arm].tok;
            self.s.lints.found.push((Lint::UnreachedPattern, at))
        }
    }
    /// Notes a number that not every type can have.
    pub fn note_number(&mut self, ty: Ty, is: Number, is_negative: bool, at: u32) {
        if !is.is_small() || is_negative {
            self.s.lints.large.push(Large { ty, is, is_negative, at })
        }
    }
    pub fn note_name(&mut self, ty: Ty, name: Tok) {
        if self.sol.door.text(name.sym).starts_with(|c: char| c.is_uppercase()) {
            self.s.lints.names.push(NamedInPattern { ty, name })
        }
    }
    pub fn look_at_lints(&mut self) {
        for n in 0..self.s.lints.found.len() {
            if let Lint::Dropped { ty, .. } | Lint::LetNothing(ty) | Lint::ThroughNull { ty, .. } = &mut self.s.lints.found[n].0 {
                *ty = self.sol.ty.resolve(*ty)
            }
        }
        for (n, local) in self.s.out.locals.iter().enumerate() {
            let uses = self.s.lints.uses.get(n).copied().unwrap_or_default();
            if let Some(name) = local.name
                && uses.read == 0
                && local.at != 0
            {
                self.s.lints.found.push((Lint::Unread { name, is_assigned: uses.assigned > 0 }, local.at))
            }
        }
        for (at, is_needed) in std::mem::take(&mut self.s.lints.blocks) {
            if !is_needed {
                self.s.lints.found.push((Lint::NeedlessUnsafe, at))
            }
        }
        for large in std::mem::take(&mut self.s.lints.large) {
            // `-10..=0u8`: when the sign was read, the type was not known.
            if large.is_negative && matches!(self.sol.ty.kind(large.ty), TyKind::Int(int) if !int.signed()) {
                self.error_at(Wrong::TraitNotThere, large.at)
            } else if let Some(ty) = self.is_too_large(large) {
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
