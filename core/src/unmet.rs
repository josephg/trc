//! Why a trait does not hold for a type: rustc tells of the innermost type that lacks it, `Bar: Copy` where
//! `Option<Bar>` has to be `Copy`. Looked up once the error is certain.
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};

/// `args: tr`, which an impl has to prove.
#[derive(Clone, Copy, PartialEq)]
pub struct Goal {
    pub tr: TraitId,
    pub args: Ty,
}

/// Why a bound does not hold.
pub struct Innermost {
    /// What is missing in the end.
    pub goal: Goal,
    /// Is it asked of one of the parts of a type?
    pub inside: bool,
    /// The impls that ask for it, the last one first, by what they would prove.
    pub impls: Vec<Goal>,
}

/// The notes that say what impls are needed for: all of a few, else the first and the last.
pub fn notes_of_impls(texts: Vec<String>) -> Vec<String> {
    let hidden = texts.len().saturating_sub(2);
    if hidden == 0 {
        return texts;
    }
    let plural = if hidden == 1 { "" } else { "s" };
    let between = format!("{hidden} redundant requirement{plural} hidden");
    vec![texts[0].clone(), between, texts[texts.len() - 1].clone()]
}

impl G {
    /// "required for `A` to implement `B`". None for an impl of this program: rustc shows where that is, too.
    pub fn need_of_impl(&self, goal: Goal) -> Option<String> {
        let of = &self.traits[goal.tr];
        let args = self.trargs(goal.tr, &goal.args);
        if self.own(of.tok) || self.adt(args[0]).is_some_and(|adt| self.own(adt.tok)) {
            return None;
        }
        let given = self
            .written_args(goal.tr, args[0], &args[1..])
            .iter()
            .map(|ty| self.tyname(*ty))
            .collect::<Vec<_>>();
        let of = format!("{}{}", self.name(of.name), crate::wording::listed(&given));
        Some(format!("required for `{}` to implement `{of}`", self.tyname(args[0])))
    }
    /// The bound at the bottom of `all: first`, which does not hold.
    #[cold]
    pub fn innermost(&self, first: TraitId, all: Ty) -> Innermost {
        let mut impls = vec![];
        let (mut tr, mut args) = (first, all);
        let mut inside = false;
        for _ in 0..32 {
            if args & LOCAL != 0 || self.hasp(args) || self.hasj(args) {
                break;
            }
            let me = self.trargs(tr, &args)[0];
            let next = match self.failing_bound(tr.into(), args) {
                // The caller asks about a trait.
                Some(bound) => {
                    let bound = bound.and_then(|b| Some((b.tr.as_trait()?, b.args)));
                    impls.extend(bound.map(|_| Goal { tr, args }));
                    bound
                }
                None if tr <= CLONE || self.is_auto(tr) => {
                    let part = self.held(tr, me).into_iter().find(|part| !self.holds(tr.into(), *part, 0));
                    inside |= part.is_some();
                    part.map(|part| (tr, part))
                }
                None => None,
            };
            match next {
                Some(next) if next != (tr, args) => (tr, args) = next,
                _ => break,
            }
        }
        // Of the same type rustc says what was asked for in the first place: `String: Pattern`, not `String: FnMut`.
        let me = |tr: TraitId, args: Ty| self.trargs(tr, &args)[0];
        if tr != first && args & LOCAL == 0 {
            let (mut asked, found) = (me(first, all), me(tr, args));
            let same = asked == found;
            while is_ptr(asked) && self.deref(asked).0 <= MUTREF {
                asked = self.deref(asked).1;
            }
            if same || asked == found {
                return Innermost { goal: Goal { tr: first, args: all }, inside: false, impls: vec![] };
            }
        }
        impls.reverse();
        Innermost { goal: Goal { tr, args }, inside, impls }
    }
    /// The bound that keeps the only impl for `args` from being one. None if there is no such impl, `Some(None)` if
    /// there are several or it says no.
    fn failing_bound(&self, tr: Asks, args: Ty) -> Option<Option<Bound>> {
        let mut found = None;
        for i in self.all(&self.timpls) {
            let im = &self.timpls[i];
            if im.tr != tr.expect_trait() || im.part {
                continue;
            }
            let mut with = vec![NONE; im.np as usize];
            if !self.matr(im.args, args, &mut with, im.rlx) {
                continue;
            }
            if self.not_recommended(im) {
                return Some(None);
            }
            // Those for all fn pointers count for nothing else.
            let bounds = self.bounds.slice(im.b0 as usize, im.nb as usize);
            if bounds.iter().any(|b| b.tr.is_trait() && self.fn_ptr_trait(b.tr.expect_trait())) {
                continue;
            }
            if found.is_some() || im.neg || with.contains(&NONE) {
                return Some(None);
            }
            let fails = |b: &Bound| b.tr.is_trait() && !self.hasj(b.args) && !self.holds(b.tr, b.args, 0);
            found = Some(
                bounds
                    .iter()
                    .map(|b| Bound { tr: b.tr, args: self.subst(b.args, &with) })
                    .find(fails),
            );
        }
        found
    }
    /// Has `im` the attribute `#[diagnostic::do_not_recommend]`?
    pub fn not_recommended(&self, im: &TImpl) -> bool {
        if im.tok == 0 || im.tok >= crate::X0 || !self.own(im.tok) {
            return false;
        }
        let mut start = im.tok;
        while start > 1 && self.tok(start) != kw(s::IMPL) {
            start -= 1;
        }
        while start > 1 && self.tok(start - 1).kind() == k::RB {
            let open = crate::attr::open_of(self, start - 1);
            let word = self.tok(start - 2);
            if word.kind() == k::IDENT && self.name(word.payload()) == "do_not_recommend" {
                return true;
            }
            start = open - 1;
        }
        false
    }
    /// What a value of type `ty` holds, all of which must have trait `tr`.
    fn held(&self, tr: TraitId, ty: Ty) -> Vec<Ty> {
        if mods(ty) != 0 {
            return vec![];
        }
        let list = |from: u32, n: u32| self.tylist.slice(from as usize, n as usize).to_vec();
        match self.tys[ty as usize] {
            Tk::Tuple(from, n) => list(from, n),
            Tk::Array(part, _) | Tk::Slice(part) => vec![part],
            // What is derived asks it of the arguments.
            Tk::App(a, from, n) if tr <= CLONE => {
                let derives = self.adts[a as usize].derive >> tr.bits() & 1 != 0;
                let args = list(from, n);
                // Where the fields have the trait anyway, only what is derived is to blame.
                let adt = &self.adts[a as usize];
                let fields = self.fields.slice(adt.f0 as usize, adt.nf as usize);
                let needed = fields
                    .iter()
                    .any(|field| !self.holds(tr.into(), self.subst(field.ty, &args), 0));
                if derives && needed {
                    args
                } else {
                    vec![]
                }
            }
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if tr > CLONE => {
                let args = if let Tk::App(_, from, n) = self.tys[ty as usize] {
                    list(from, n)
                } else {
                    vec![]
                };
                let adt = &self.adts[a as usize];
                self.fields
                    .slice(adt.f0 as usize, adt.nf as usize)
                    .iter()
                    .map(|field| self.subst(field.ty, &args))
                    .collect()
            }
            Tk::Closure(c, args) if self.coro(ty).is_none() => {
                let clo = &self.clos[c as usize];
                let captures = list(clo.caps, clo.ncaps);
                captures.into_iter().map(|part| self.subst(part, self.tuple_of(args))).collect()
            }
            _ => vec![],
        }
    }
}
