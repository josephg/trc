//! Do the patterns of a `match` cover all there is? By the usual matrix, a column at a time.

use crate::check::Check;
use crate::code::Proj;
use crate::door::Door;
use crate::emit::{Is, Val};
use crate::items::{AdtId, ConstId, Value};
use crate::pat::{End, Lit, Pat, PatField, PatId, PatList, PatNode};
use crate::problem::Wrong;
use crate::solve::Within;
use crate::types::{IntTy, Ty, TyKind, Tys};
use std::borrow::Borrow;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
enum P {
    Wild,
    /// One way to be made: tuple, struct, reference.
    One(Vec<P>),
    Variant(u32, Vec<P>),
    /// Both ends count.
    Range(i128, i128),
    /// `before`, `after`, and whether `..` stands between.
    Slice(Vec<P>, Vec<P>, bool),
    /// Fits only something that cannot be listed.
    Other,
    Or(Vec<P>),
}

/// The patterns of an arm, one for each column.
#[derive(Clone)]
struct Row {
    parts: Vec<P>,
    /// It is the arm that is asked about.
    is_asked: bool,
}
impl Row {
    /// The same arm with other columns.
    fn with(&self, parts: Vec<P>) -> Row {
        Row { parts, is_asked: self.is_asked }
    }
}
impl std::ops::Deref for Row {
    type Target = Vec<P>;
    fn deref(&self) -> &Vec<P> {
        &self.parts
    }
}
impl std::ops::DerefMut for Row {
    fn deref_mut(&mut self) -> &mut Vec<P> {
        &mut self.parts
    }
}

impl P {
    fn is_wild(&self) -> bool {
        matches!(self, P::Wild)
    }
    /// It takes one variant or range, which `are_apart` compares by sorting.
    fn is_simple(&self) -> bool {
        matches!(self, P::Variant(..) | P::Range(..))
    }
    /// The pattern for what so many references lead to.
    fn behind(&self, references: usize) -> &P {
        match self {
            P::One(parts) if references > 0 && parts.len() == 1 => parts[0].behind(references - 1),
            _ => self,
        }
    }
    /// What takes no less: what can't be listed counts as all there is.
    fn at_most(&self) -> P {
        let all = |parts: &[P]| parts.iter().map(P::at_most).collect();
        match self {
            P::Wild | P::Other => P::Wild,
            P::One(parts) => P::One(all(parts)),
            P::Variant(n, parts) => P::Variant(*n, all(parts)),
            P::Range(a, b) => P::Range(*a, *b),
            P::Slice(a, b, dots) => P::Slice(all(a), all(b), *dots),
            P::Or(parts) => P::Or(all(parts)),
        }
    }
    fn of_value(value: Value) -> P {
        let all = |list: Vec<Value>| list.into_iter().map(P::of_value).collect();
        match value {
            Value::Number(n) => P::Range(n, n),
            Value::One(parts) => P::One(all(parts)),
            Value::Variant(n, parts) => P::Variant(n, all(parts)),
            Value::Elements(list) => P::Slice(all(list), Vec::new(), false),
            Value::Other | Value::Changeable => P::Other,
        }
    }
    /// Whatever is chosen where it has a choice, the others do not fit then.
    fn is_apart(&self) -> bool {
        match self {
            P::Wild | P::Range(..) | P::Other => true,
            P::One(parts) | P::Variant(_, parts) => parts.iter().all(P::is_apart),
            P::Slice(before, after, _) => before.iter().chain(after).all(P::is_apart),
            P::Or(all) => all.iter().all(P::is_apart) && are_apart(all),
        }
    }
    /// Surely no value fits both.
    fn excludes(&self, other: &P) -> bool {
        let some = |a: &[P], b: &[P]| a.iter().zip(b).any(|(a, b)| a.excludes(b));
        match (self, other) {
            (P::Or(all), one) | (one, P::Or(all)) => all.iter().all(|p| p.excludes(one)),
            (P::Range(a, b), P::Range(c, d)) => a <= b && c <= d && (b < c || d < a),
            (P::One(a), P::One(b)) => some(a, b),
            (P::Variant(m, a), P::Variant(n, b)) => m != n || some(a, b),
            (P::Slice(a, b, open), P::Slice(c, d, other_open)) => {
                let (len, other_len) = (a.len() + b.len(), c.len() + d.len());
                let fits = match (open, other_open) {
                    (true, true) => true,
                    (true, false) => len <= other_len,
                    (false, true) => len >= other_len,
                    (false, false) => len == other_len,
                };
                !fits || some(a, c)
            }
            _ => false,
        }
    }
}
/// No value fits two of them. Numbers and variants, as nearly always, take no longer than sorting them does.
fn are_apart<T: Borrow<P>>(all: &[T]) -> bool {
    let mut spans: Vec<(i128, i128)> = all
        .iter()
        .map(T::borrow)
        .filter_map(|p| match p {
            P::Range(a, b) if a <= b => Some((*a, *b)),
            P::Variant(n, _) => Some(((*n).into(), (*n).into())),
            _ => None,
        })
        .collect();
    if spans.len() == all.len() {
        spans.sort();
        if spans.windows(2).all(|pair| pair[0].1 < pair[1].0) {
            return true;
        }
    }
    all.iter()
        .enumerate()
        .all(|(i, p)| all[..i].iter().all(|q| p.borrow().excludes(q.borrow())))
}

/// A value that the patterns of one column are for.
#[derive(Clone, Copy)]
struct Column {
    ty: Ty,
    /// See `Exhaust::is_there`: only of such a one the variants without a value may be left out.
    is_there: bool,
}

impl<W: Door> Check<'_, '_, W> {
    /// A constant in a pattern is compared part by part: its types must have the `==` that is derived. rustc:
    /// `const_to_pat`.
    pub fn check_constants(&mut self) {
        for n in self.s.pats.all() {
            let PatNode { pat: Pat::Const(id, args), ty, tok, .. } = self.s.pats[n] else { continue };
            let ty = self.sol.ty.resolve(ty);
            let is_simple = !matches!(self.sol.ty.kind(ty), TyKind::Adt(..) | TyKind::Tuple(_) | TyKind::Array(..))
                && !matches!(self.sol.ty.kind(ty), TyKind::Slice(_) | TyKind::Ref { .. } | TyKind::FnPtr(_));
            if is_simple {
                continue;
            }
            if let Some(value) = self.value_of(id, args)
                && let Some(wrong) = self.not_structural(ty, &value)
            {
                self.error_at(wrong, tok)
            }
        }
        self.sol.s.fresh.clear()
    }
    fn not_structural(&mut self, ty: Ty, value: &Value) -> Option<Wrong> {
        let ty = self.sol.ty.shallow(ty);
        match (self.sol.ty.kind(ty), value) {
            (_, Value::Changeable) => Some(Wrong::ChangeableInPattern),
            (TyKind::FnPtr(_), _) => Some(Wrong::PointerInPattern),
            (TyKind::Adt(adt, _), _) if !self.sol.door.is_structural(adt) => Some(Wrong::NotStructural),
            (TyKind::Adt(..) | TyKind::Tuple(_) | TyKind::Ref { .. }, Value::One(parts)) => {
                let types = self.fields(ty, 0);
                types.into_iter().zip(parts).find_map(|(ty, part)| self.not_structural(ty, part))
            }
            (TyKind::Adt(..), Value::Variant(n, parts)) => {
                let types = self.fields(ty, *n);
                types.into_iter().zip(parts).find_map(|(ty, part)| self.not_structural(ty, part))
            }
            (TyKind::Array(of, _) | TyKind::Slice(of), Value::Elements(parts)) => {
                parts.first().and_then(|part| self.not_structural(of, part))
            }
            _ => None,
        }
    }
    /// Ranges in patterns begin below their end.
    pub fn check_ranges(&mut self) {
        for n in self.s.pats.all() {
            let PatNode { pat: Pat::Range { from: Some(from), to: Some(to), closed }, ty, tok, .. } = self.s.pats[n] else {
                continue;
            };
            let (Some(from), Some(to)) = (self.number_of_end(from, ty), self.number_of_end(to, ty)) else { continue };
            if closed && from > to {
                self.error_at(Wrong::RangeWithoutEnd, tok)
            } else if !closed && from >= to {
                self.error_at(Wrong::EmptyRange, tok)
            }
        }
    }
    pub fn is_covered(&mut self, pats: &[PatId], ty: Ty, is_there: bool) -> bool {
        // Without arms the type alone says that there is no value.
        let is_there = is_there || pats.is_empty();
        // Nearly always each arm takes a variant whole, or all: then no type is looked at.
        let mut taken = Vec::new();
        let is_open = matches!(self.sol.ty.kind(ty), TyKind::Adt(adt, _) if self.sol.is_open_adt(adt));
        if self.variants_taken(pats, &mut taken) || !is_open && !taken.is_empty() && !taken.contains(&false) {
            return true;
        }
        let rows = pats.iter().map(|pat| Row { parts: vec![self.lower(*pat)], is_asked: false }).collect();
        self.s.lints.cover_steps_left = 1 << 20;
        let covered = self.covers(rows, vec![Column { ty, is_there }], false, 0);
        self.sol.s.fresh.clear();
        covered
    }
    /// The arms that no value gets to, as those before take all that they are for. `arms`: each with whether a guard
    /// may refuse. In doubt an arm is reached.
    pub fn unreached_arms(&mut self, arms: &[(PatId, bool)], ty: Ty, is_there: bool) -> Vec<PatId> {
        /// More arms that are not simply different from each other are not looked at.
        const MOST: usize = 100;
        let lowered: Vec<P> = arms.iter().map(|(pat, _)| self.lower(*pat)).collect();
        let column = Column { ty, is_there };
        let last = lowered.last().is_some_and(P::is_wild);
        let (firsts, rest) = lowered.split_at(lowered.len() - usize::from(last));
        // As nearly always, no value fits two arms, but for the last one that takes whatever is left.
        let mut asked: Vec<usize> = Vec::new();
        // `match self { E::A => .. }` looks at a reference. Behind one, a variant without a value counts like any other.
        let mut references = 0;
        let mut seen = ty;
        while let TyKind::Ref { to, .. } = self.sol.ty.kind(seen) {
            (references, seen) = (references + 1, to)
        }
        let plain: Vec<&P> = firsts.iter().map(|p| p.behind(references)).collect();
        if !plain.iter().all(|p| p.is_simple()) || !are_apart(&plain) {
            if arms.len() > MOST {
                return vec![];
            }
            asked.extend(0..firsts.len())
        }
        asked.extend((!rest.is_empty()).then_some(firsts.len()));
        let mut unreached = Vec::new();
        for n in asked {
            let is_taken = |(i, _): &(usize, &P)| *i == n || !arms[*i].1;
            let rows = lowered[..=n].iter().enumerate().filter(is_taken);
            let row = |(i, p): (usize, &P)| Row {
                parts: vec![if i == n { p.at_most() } else { p.clone() }],
                is_asked: i == n,
            };
            let rows: Vec<Row> = rows.map(row).collect();
            self.s.lints.steps_left = 5_000;
            if rows.len() > 1 && self.covers(rows, vec![column], true, 0) {
                unreached.push(arms[n].0)
            }
        }
        self.sol.s.fresh.clear();
        unreached
    }
    /// The same of the alternatives of arm `n`, `A | B`, that no value gets to.
    pub fn unreached_alternatives(&mut self, arms: &[(PatId, bool)], n: usize, column: (Ty, bool)) -> Vec<PatId> {
        let Pat::Or { subs, .. } = self.s.pats[arms[n].0].pat else { return vec![] };
        let subs = self.subs(subs);
        let own: Vec<P> = subs.iter().map(|sub| self.lower(*sub)).collect();
        // As nearly always, each is for something else, and no arm stands before that takes them.
        if n == 0 && own.iter().all(P::is_simple) && are_apart(&own.iter().collect::<Vec<_>>()) {
            return vec![];
        }
        let before: Vec<P> = arms[..n].iter().filter(|arm| !arm.1).map(|arm| self.lower(arm.0)).collect();
        if before.len() + own.len() > 100 {
            return vec![];
        }
        let mut unreached = Vec::new();
        for asked in 0..own.len() {
            // A guard may refuse what fits the first, and be asked once more for the next.
            let own_before = if arms[n].1 { 0 } else { asked };
            let rows = before.iter().chain(&own[..own_before]).map(|p| Row { parts: vec![p.clone()], is_asked: false });
            let mut rows: Vec<Row> = rows.collect();
            rows.push(Row { parts: vec![own[asked].at_most()], is_asked: true });
            self.s.lints.steps_left = 5_000;
            if rows.len() > 1 && self.covers(rows, vec![Column { ty: column.0, is_there: column.1 }], true, 0) {
                unreached.push(subs[asked])
            }
        }
        self.sol.s.fresh.clear();
        unreached
    }

    /// Whether the value of a place is one of its type. Behind a pointer or in a union it need not be. rustc:
    /// `is_known_valid_scrutinee`.
    pub fn is_there(&mut self, val: &Val) -> bool {
        let pl = match val.is {
            Is::Op(_) => return true,
            Is::Behind(..) => return false,
            Is::Place(pl) => pl,
        };
        let mut ty = self.s.out.locals[pl.local.index()].ty;
        for i in pl.from..pl.from + pl.len {
            let proj = self.s.out.projs[i as usize];
            if matches!(proj, Proj::Deref) || self.is_union(ty) {
                return false;
            }
            ty = self.proj_ty(ty, proj);
        }
        true
    }

    /// No value fits two choices of its `|`.
    pub fn choices_exclude_each_other(&self, n: PatId) -> bool {
        self.lower(n).is_apart()
    }

    /// Does it name a constant whose value nobody can tell?
    pub fn has_unknown_value(&self, n: PatId) -> bool {
        let is_unknown = |id, args| self.value_of(id, args).is_none();
        match self.s.pats[n].pat {
            Pat::Const(id, args) => is_unknown(id, args),
            Pat::Range { from, to, .. } => [from, to]
                .iter()
                .any(|end| matches!(end, Some(End::Const(id, args)) if is_unknown(*id, *args))),
            Pat::Bind { sub, .. } => sub.is_some_and(|sub| self.has_unknown_value(sub)),
            Pat::Ref { sub, .. } => self.has_unknown_value(sub),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } | Pat::Or { subs, .. } => {
                self.s.pats.list(subs).iter().any(|sub| self.has_unknown_value(*sub))
            }
            _ => false,
        }
    }
    /// The numbers and ranges that arms are for, `1` or `0..10`, also as alternatives: the first and the last number, and
    /// whether it is written without its end.
    pub fn ranges_of(&self, arms: &[(PatId, bool)], ty: Ty) -> Vec<(PatId, (i128, i128), bool)> {
        let mut todo: Vec<PatId> = arms.iter().rev().map(|arm| arm.0).collect();
        let mut ranges = Vec::new();
        while let Some(n) = todo.pop() {
            match self.s.pats[n].pat {
                Pat::Or { subs, .. } => todo.extend(self.s.pats.list(subs).iter().rev()),
                Pat::Bind { sub: Some(sub), .. } => todo.push(sub),
                Pat::Lit(_) | Pat::Range { .. } => {
                    if let P::Range(from, to) = self.lower(n) {
                        let is_open = matches!(self.s.pats[n].pat, Pat::Range { to: Some(_), closed: false, .. });
                        ranges.push((n, (from, to), is_open && matches!(self.sol.ty.kind(ty), TyKind::Int(_))))
                    }
                }
                _ => {}
            }
        }
        ranges
    }
    pub fn largest(&self, ty: Ty) -> i128 {
        self.ends(ty).1
    }
    /// It fits whatever comes.
    pub fn takes_all(&self, n: PatId) -> bool {
        match self.s.pats[n].pat {
            Pat::Wild | Pat::Rest => true,
            Pat::Bind { sub, .. } => sub.is_none_or(|sub| self.takes_all(sub)),
            Pat::Ref { sub, .. } => self.takes_all(sub),
            Pat::Tuple { subs } => self.all_take_all(subs),
            Pat::Ctor { adt, subs, .. } => !self.sol.door.adt_again(adt).is_enum && self.all_take_all(subs),
            _ => false,
        }
    }
    fn all_take_all(&self, list: PatList) -> bool {
        self.s.pats.list(list).iter().all(|n| self.takes_all(*n))
    }
    /// Marks the variants of which these patterns take every value; `true` if one takes all there is.
    fn variants_taken(&self, pats: &[PatId], taken: &mut Vec<bool>) -> bool {
        pats.iter().any(|&n| match self.s.pats[n].pat {
            Pat::Ctor { adt, variant, subs, .. } if self.sol.door.adt_again(adt).is_enum => {
                if self.all_take_all(subs) {
                    if taken.is_empty() {
                        taken.resize(self.sol.door.adt_again(adt).variants.len(), false)
                    }
                    taken[variant as usize] = true;
                }
                false
            }
            Pat::Bind { sub: Some(sub), .. } => self.variants_taken(&[sub], taken),
            Pat::Or { subs, .. } => self.variants_taken(self.s.pats.list(subs), taken),
            _ => self.takes_all(n),
        })
    }

    fn ends(&self, ty: Ty) -> (i128, i128) {
        match self.sol.ty.kind(ty) {
            TyKind::Bool => (0, 1),
            TyKind::Char => (0, 0x10FFFF),
            // Their size is not to be relied on: one more at the ends, which only an open range has.
            TyKind::Int(IntTy::Usize) => (0, 1 << 64),
            TyKind::Int(IntTy::Isize) => (-(1 << 63) - 1, 1 << 63),
            TyKind::Int(IntTy::I128 | IntTy::U128) => (i128::MIN, i128::MAX),
            TyKind::Int(int) if int.signed() => (-(1i128 << (int.bits() - 1)), (1i128 << (int.bits() - 1)) - 1),
            TyKind::Int(int) => (0, (1i128 << int.bits()) - 1),
            _ => (0, 0),
        }
    }
    /// In the order of the type's values. Those of `u128` are moved down by half, as not all of them are an `i128`.
    fn number(&self, lit: Lit, ty: Ty) -> i128 {
        match self.sol.ty.kind(ty) {
            TyKind::Int(IntTy::U128) => (lit.value ^ (1 << 127)).cast_signed(),
            _ => lit.value.cast_signed(),
        }
    }

    pub fn value_of(&self, id: ConstId, args: Tys) -> Option<Value> {
        let args: Vec<Ty> = self.sol.ty.list(args).iter().map(|ty| self.sol.ty.shallow(*ty)).collect();
        self.sol.door.value(id, &args)
    }
    fn number_of_end(&self, end: End, ty: Ty) -> Option<i128> {
        match end {
            End::Lit(lit) => Some(self.number(lit, ty)),
            End::Float { .. } => None,
            End::Const(id, args) => match self.value_of(id, args) {
                Some(Value::Number(n)) => Some(n),
                _ => None,
            },
        }
    }
    fn lower(&self, n: PatId) -> P {
        let PatNode { pat, ty, derefs, .. } = self.s.pats[n];
        let all = |list: &[PatId]| -> Vec<P> { list.iter().map(|s| self.lower(*s)).collect() };
        let mut p = match pat {
            Pat::Wild | Pat::Rest | Pat::Error => P::Wild,
            Pat::Bind { sub, .. } => sub.map_or(P::Wild, |sub| self.lower(sub)),
            Pat::Lit(lit) => {
                let n = self.number(lit, ty);
                P::Range(n, n)
            }
            Pat::Range { from, to, closed } => {
                let (low, high) = self.ends(ty);
                let number = |end| self.number_of_end(end, ty);
                let (Some(from), Some(last)) = (from.map_or(Some(low), number), to.map_or(Some(high), number)) else {
                    return P::Other;
                };
                let is_open = to.is_some() && !closed;
                // Nothing is below the least number.
                let last = if is_open { last.checked_sub(1) } else { Some(last) };
                last.map_or(P::Other, |last| P::Range(from, last))
            }
            Pat::Const(id, args) => self.value_of(id, args).map_or(P::Other, P::of_value),
            Pat::Str(_) | Pat::Bytes(_) | Pat::Float(..) => P::Other,
            Pat::Ref { sub, .. } => P::One(vec![self.lower(sub)]),
            Pat::Or { subs, .. } => P::Or(all(&self.subs(subs))),
            Pat::Tuple { subs } | Pat::Ctor { subs, .. } => {
                let count = match (pat, self.sol.ty.kind(ty)) {
                    (Pat::Ctor { adt, variant, .. }, _) => {
                        self.sol.door.adt_again(adt).variants[variant as usize].fields.len()
                    }
                    (_, TyKind::Tuple(tys)) => tys.len as usize,
                    _ => 0,
                };
                let mut parts = vec![P::Wild; count];
                for sub in self.subs(subs) {
                    if let PatField::At(field) = self.s.pats[sub].field
                        && let Some(slot) = parts.get_mut(field as usize)
                    {
                        *slot = self.lower(sub)
                    }
                }
                match pat {
                    Pat::Ctor { adt, variant, .. } if self.sol.door.adt_again(adt).is_enum => {
                        P::Variant(variant, parts)
                    }
                    _ => P::One(parts),
                }
            }
            Pat::Slice { subs } => {
                let list = self.subs(subs);
                match list.iter().position(|s| self.is_rest(*s)) {
                    None => P::Slice(all(&list), Vec::new(), false),
                    Some(at) => P::Slice(all(&list[..at]), all(&list[at + 1..]), true),
                }
            }
        };
        for _ in 0..derefs {
            p = P::One(vec![p])
        }
        p
    }

    /// No value of this type can be there.
    fn is_empty(&mut self, ty: Ty) -> bool {
        self.asked_within(|this, within| this.is_empty_within(ty, within))
    }
    fn variant_is_empty(&mut self, ty: Ty, variant: u32) -> bool {
        self.asked_within(|this, within| this.variant_is_empty_within(ty, variant, within))
    }
    fn asked_within(&mut self, ask: impl FnOnce(&mut Self, &mut Within<bool>) -> bool) -> bool {
        let mut within = Within::default();
        let is = ask(self, &mut within);
        self.sol.s.endless |= within.endless;
        is
    }
    fn is_empty_within(&mut self, ty: Ty, within: &mut Within<bool>) -> bool {
        match self.sol.ty.kind(ty) {
            TyKind::Never => true,
            TyKind::Tuple(tys) => within.answer(ty, false, |within| {
                (0..tys.len).any(|i| self.is_empty_within(self.sol.ty.item(tys, i), within))
            }),
            TyKind::Array(of, len) => {
                self.sol.ty.len_of(len).is_some_and(|n| n > 0) && self.is_empty_within(of, within)
            }
            TyKind::Adt(adt, _) if self.sol.adt(adt).inhabited => false,
            TyKind::Adt(adt, _) => {
                let count = self.sol.adt(adt).variants.len();
                within
                    .answer(ty, false, |within| (0..count).all(|n| self.variant_is_empty_within(ty, n as u32, within)))
            }
            _ => false,
        }
    }
    fn variant_is_empty_within(&mut self, ty: Ty, variant: u32, within: &mut Within<bool>) -> bool {
        // Nobody may rely on what a private field has, or on a type of another crate that may get more fields.
        let is_seen: Vec<bool> = match self.sol.ty.kind(ty) {
            TyKind::Adt(adt, _) => {
                let variant = &self.sol.adt(adt).variants[variant as usize];
                let is_open = self.sol.door.is_open(variant.is_open);
                variant
                    .fields
                    .iter()
                    .map(|f| !is_open && self.sol.door.is_visible(f.within))
                    .collect()
            }
            _ => Vec::new(),
        };
        let fields = self.fields(ty, variant).into_iter().enumerate();
        fields
            .filter(|(n, _)| is_seen.get(*n).copied().unwrap_or(true))
            .any(|(_, ty)| self.is_empty_within(ty, within))
    }
    fn columns(&mut self, of: Column, variant: u32) -> Vec<Column> {
        let is_there = of.is_there && !matches!(self.sol.ty.kind(of.ty), TyKind::Ref { .. });
        self.fields(of.ty, variant)
            .into_iter()
            .map(|ty| Column { ty, is_there })
            .collect()
    }
    fn fields(&mut self, ty: Ty, variant: u32) -> Vec<Ty> {
        match self.sol.ty.kind(ty) {
            TyKind::Tuple(tys) => self.sol.ty.list(tys).to_vec(),
            TyKind::Ref { to, .. } => vec![to],
            TyKind::Adt(adt, args) => {
                let fields = &self.sol.adt(adt).variants[variant as usize].fields;
                fields.iter().map(|f| self.sol.inst(f.ty.erased, args)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Is each value taken by some row? If one of the rows is asked about, only the values that this one takes count,
    /// and only what the others take.
    fn covers(&mut self, rows: Vec<Row>, tys: Vec<Column>, asks: bool, depth: u32) -> bool {
        if asks {
            if !rows.iter().any(|row| row.is_asked) {
                return true;
            }
            // It may take very long, and nothing depends on it.
            self.s.lints.steps_left = self.s.lints.steps_left.saturating_sub(1);
            if self.s.lints.steps_left == 0 {
                return false;
            }
        } else {
            self.s.lints.cover_steps_left = self.s.lints.cover_steps_left.saturating_sub(1);
            if self.s.lints.cover_steps_left == 0 {
                return false;
            }
        }
        let Some(&column) = tys.last() else {
            return rows.iter().any(|row| !row.is_asked);
        };
        let ty = column.ty;
        // The column that is looked at is the last one, as it is cheap to take away.
        let mut flat = Vec::with_capacity(rows.len());
        for row in rows {
            flatten(row, &mut flat)
        }
        let rest = &tys[..tys.len() - 1];
        if column.is_there && self.is_empty(ty) {
            return true;
        }
        if depth > 200 {
            return !asks;
        }
        let all_wild = flat.iter().all(|row| matches!(row.last(), Some(P::Wild)));
        if all_wild {
            for row in &mut flat {
                row.pop();
            }
            return self.covers(flat, rest.to_vec(), asks, depth + 1);
        }
        match self.sol.ty.kind(ty) {
            TyKind::Error => true,
            TyKind::Adt(adt, _) if self.sol.adt(adt).is_enum => self.covers_variants(adt, flat, column, rest, asks, depth),
            TyKind::Bool | TyKind::Char | TyKind::Int(_) => self.covers_numbers(flat, ty, rest, asks, depth),
            TyKind::Array(..) | TyKind::Slice(_) => self.covers_slices(flat, column, rest, asks, depth),
            TyKind::Tuple(_) | TyKind::Adt(..) | TyKind::Ref { .. }
                if flat.iter().any(|row| matches!(row.last(), Some(P::One(_)))) =>
            {
                let fields = self.columns(column, 0);
                for row in &mut flat {
                    match row.pop() {
                        Some(P::One(parts)) => row.extend(parts),
                        _ => row.extend(vec![P::Wild; fields.len()]),
                    }
                }
                self.covers(flat, [rest, &fields].concat(), asks, depth + 1)
            }
            // Texts and the like: only what takes all of them counts.
            _ => {
                let rows = flat
                    .into_iter()
                    .filter(|row| matches!(row.last(), Some(P::Wild)))
                    .map(|mut row| {
                        row.pop();
                        row
                    })
                    .collect();
                self.covers(rows, rest.to_vec(), asks, depth + 1)
            }
        }
    }
    fn covers_variants(&mut self, adt: AdtId, flat: Vec<Row>, column: Column, rest: &[Column], asks: bool, depth: u32) -> bool {
        let mut by_variant: BTreeMap<u32, Vec<Row>> = BTreeMap::new();
        let mut wild = Vec::new();
        for mut row in flat {
            match row.pop() {
                Some(P::Variant(n, parts)) => {
                    row.extend(parts);
                    by_variant.entry(n).or_default().push(row);
                }
                _ => wild.push(row),
            }
        }
        // Those that may come.
        if self.sol.is_open_adt(adt) && !self.covers(wild.clone(), rest.to_vec(), asks, depth + 1) {
            return false;
        }
        // The rows of all others are more than those of a variant that no row names: if these do, all do. With many
        // columns the work would double with each.
        let count = self.sol.adt(adt).variants.len() as u32;
        let is_left_out = (0..count).any(|n| !by_variant.contains_key(&n));
        if !asks && is_left_out && self.covers(wild.clone(), rest.to_vec(), asks, depth + 1) {
            return true;
        }
        for n in 0..self.sol.adt(adt).variants.len() as u32 {
            if column.is_there && self.variant_is_empty(column.ty, n) {
                continue;
            }
            let fields = self.columns(column, n);
            let mut rows = by_variant.remove(&n).unwrap_or_default();
            rows.extend(wild.iter().map(|row| row.with([&row[..], &vec![P::Wild; fields.len()]].concat())));
            if !self.covers(rows, [rest, &fields].concat(), asks, depth + 1) {
                return false;
            }
        }
        true
    }

    /// Each range that the patterns tell apart.
    fn covers_numbers(&mut self, flat: Vec<Row>, ty: Ty, rest: &[Column], asks: bool, depth: u32) -> bool {
        let (low, high) = self.ends(ty);
        let span = |row: &Row| match row.last() {
            Some(P::Range(a, b)) => Some((*a, *b)),
            Some(P::Wild) => Some((low, high)),
            _ => None,
        };
        let mut spans: Vec<(i128, i128)> = flat.iter().filter_map(span).filter(|(a, b)| a <= b).collect();
        // Nothing lies between the two halves of `char`.
        let surrogates = matches!(self.sol.ty.kind(ty), TyKind::Char);
        if surrogates {
            spans.push((0xD800, 0xDFFF))
        }
        spans.sort();
        if rest.is_empty() {
            // Of the rows that are not asked about, if one is; else those are all.
            let of = |is_asked: bool| flat.iter().filter(move |row| row.is_asked == is_asked).filter_map(span).filter(|(a, b)| a <= b);
            if !asks {
                return is_within(&spans, (low, high));
            }
            let mut others: Vec<(i128, i128)> = of(false).chain(surrogates.then_some((0xD800, 0xDFFF))).collect();
            others.sort();
            return of(true).all(|asked| is_within(&others, asked));
        }
        // Where something begins or has ended; the last part goes on to the end.
        let ended = |b: i128| b.checked_add(1).filter(|next| *next <= high);
        let wild = flat.iter().filter(|row| matches!(row.last(), Some(P::Wild))).count();
        let mut cuts: Vec<i128> = spans
            .iter()
            .flat_map(|(a, b)| [Some(*a), ended(*b)])
            .flatten()
            .chain([low])
            .collect();
        cuts.sort();
        cuts.dedup();
        for (i, &a) in cuts.iter().enumerate() {
            let b = cuts.get(i + 1).map_or(high, |next| next - 1);
            if surrogates && a >= 0xD800 && b <= 0xDFFF {
                continue;
            }
            let rows: Vec<Row> = flat
                .iter()
                .filter(|row| span(row).is_some_and(|(x, y)| x <= a && b <= y))
                .map(|row| row.with(row[..row.len() - 1].to_vec()))
                .collect();
            // All other parts have these rows and more.
            if !asks && rows.len() == wild {
                return self.covers(rows, rest.to_vec(), asks, depth + 1);
            }
            if !self.covers(rows, rest.to_vec(), asks, depth + 1) {
                return false;
            }
        }
        true
    }

    /// Each length that the patterns tell apart.
    fn covers_slices(&mut self, flat: Vec<Row>, column: Column, rest: &[Column], asks: bool, depth: u32) -> bool {
        let ty = column.ty;
        let (TyKind::Array(of, _) | TyKind::Slice(of)) = self.sol.ty.kind(ty) else {
            unreachable!("only for these")
        };
        let len = match self.sol.ty.kind(ty) {
            TyKind::Array(_, len) => self.sol.ty.len_of(len).map(|n| n as usize),
            _ => None,
        };
        let most = flat
            .iter()
            .map(|row| match row.last() {
                Some(P::Slice(a, b, _)) => a.len() + b.len(),
                _ => 0,
            })
            .max()
            .unwrap_or(0);
        // Longer ones are all alike. Of an array only so much is looked at as patterns speak of.
        let lens: Vec<usize> = match len {
            Some(len) => vec![len.min(most)],
            None => (0..=most + 1).collect(),
        };
        for len_now in lens {
            let alike = len.is_some() || len_now > most;
            let mut rows = Vec::new();
            for row in &flat {
                let (last, before) = row.split_last().expect("a column");
                let mut row = row.with(before.to_vec());
                match last {
                    P::Wild => row.extend(vec![P::Wild; len_now]),
                    P::Slice(a, b, dots)
                        if a.len() + b.len() == len_now && (*dots || !alike || len.is_some())
                            || *dots && a.len() + b.len() < len_now =>
                    {
                        row.extend(a.iter().cloned());
                        row.extend(vec![P::Wild; len_now - a.len() - b.len()]);
                        row.extend(b.iter().cloned());
                    }
                    _ => continue,
                }
                rows.push(row);
            }
            if !self.covers(rows, [rest, &vec![Column { ty: of, ..column }; len_now]].concat(), asks, depth + 1) {
                return false;
            }
        }
        true
    }
}

/// One row for each alternative of `|` in the last column.
fn flatten(mut row: Row, out: &mut Vec<Row>) {
    if !matches!(row.last(), Some(P::Or(_))) {
        return out.push(row);
    }
    let Some(P::Or(all)) = row.pop() else {
        unreachable!("seen")
    };
    for one in all {
        let mut row = row.clone();
        row.push(one);
        flatten(row, out);
    }
}

/// Do these, which are sorted by where they begin, take all numbers from `first` to `last` together?
fn is_within(spans: &[(i128, i128)], (first, last): (i128, i128)) -> bool {
    let mut next = first;
    for &(a, b) in spans {
        if a > next {
            return false;
        }
        if b >= last {
            return true;
        }
        next = next.max(b + 1);
    }
    false
}
