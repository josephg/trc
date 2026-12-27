//! Why a trait does not hold for a type: rustc tells of the innermost type that lacks it, `Bar: Copy` where
//! `Option<Bar>` has to be `Copy`. Looked up once the error is certain.
use crate::fail::{unless_wrong, Labelled, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::{fail::Written, spans};

/// `args: tr`, which an impl has to prove.
#[derive(Clone, Copy, PartialEq)]
pub struct Goal {
    pub tr: TraitId,
    pub args: Ty,
}

/// What stands between a bound that was asked for and one that does not hold.
#[derive(Clone, Copy)]
pub enum Step {
    /// An impl asks for it, to prove this.
    Impl(Goal),
    /// A value of this type holds one of the type that lacks the trait.
    Within(Ty),
}

/// Why a bound does not hold.
pub struct Innermost {
    /// What is missing in the end.
    pub goal: Goal,
    /// From there up to what was asked for.
    pub steps: Vec<Step>,
    /// What was asked for, if that is another trait of the same type.
    pub root: Option<Goal>,
}

/// What rustc says of the `steps` between, each with what `tell` has for it. Of impls of one trait after another only
/// the first and the last are told, that without its place.
pub fn notes_of<S>(steps: &[S], tr: impl Fn(&S) -> Option<TraitId>, tell: impl Fn(usize) -> Remark) -> Vec<Remark> {
    let note = |text: String| Remark { level: "note", text, ..Remark::default() };
    let mut seen = vec![];
    let mut notes = vec![];
    let mut next = 0;
    while next < steps.len() {
        let told = next;
        notes.push(tell(told));
        next += 1;
        let Some(of) = tr(&steps[told]) else { continue };
        seen.push(of);
        while let Some(of) = steps.get(next).and_then(&tr) {
            if !seen.contains(&of) {
                break;
            }
            next += 1;
        }
        let hidden = next - told - 1;
        if hidden > 0 {
            let plural = if hidden == 1 { "" } else { "s" };
            notes.push(note(format!("{hidden} redundant requirement{plural} hidden")));
            notes.push(note(tell(next - 1).text));
        }
    }
    notes
}

impl G {
    /// The notes for `steps`, of which the first is for the type `inner`.
    #[cold]
    pub fn notes_of_steps(&self, inner: Ty, steps: &[Step]) -> Vec<Remark> {
        let me = |step: &Step| match step {
            Step::Impl(goal) => self.trargs(goal.tr, &goal.args)[0],
            Step::Within(ty) => *ty,
        };
        let tr = |step: &Step| match step {
            Step::Impl(goal) => Some(goal.tr),
            Step::Within(_) => None,
        };
        let tell = |i: usize| match steps[i] {
            Step::Impl(goal) => self.need_of_impl(goal),
            Step::Within(ty) => self.holds_a(ty, i.checked_sub(1).map_or(inner, |i| me(&steps[i]))),
        };
        notes_of(steps, tr, tell)
    }
    /// "required because it appears within the type `whole`", which holds a `part`.
    fn holds_a(&self, whole: Ty, part: Ty) -> Remark {
        let is_closure = matches!(self.tys[whole.base()], Tk::Closure(..)) && mods(whole) == 0;
        let text = if is_closure {
            "required because it's used within this closure".into()
        } else {
            format!("required because it appears within the type `{}`", self.tyname(whole))
        };
        let mut places = vec![];
        if let Tk::Closure(closure, _) = self.tys[whole.base()] {
            let tok = Some(self.clos[closure].tok).filter(|tok| *tok < crate::X0);
            places.extend(tok.map(|tok| Labelled { tok, extent: Extent::Closure, label: String::new() }));
        }
        let mut primaries = 0;
        if let Some(adt) = self.adt(whole).filter(|adt| mods(whole) == 0 && adt.is_written()) {
            if self.own(adt.tok) {
                places = unless_wrong(|| self.fields_of(whole, part, adt)).unwrap_or_default();
                primaries = places.len();
            }
            let name = Labelled {
                tok: crate::attr::name_at(self, adt),
                extent: Extent::Token,
                label: String::new(),
            };
            places.push(if places.is_empty() {
                name
            } else {
                Labelled { extent: Extent::Line, ..name }
            });
        }
        Remark { level: "note", text, places, primaries, ..Remark::default() }
    }
    /// The fields of the struct or enum `whole` of this program that are of the type `part`.
    fn fields_of(&self, whole: Ty, part: Ty, adt: &Adt) -> Vec<Labelled> {
        let args = match self.tys[whole.base()] {
            Tk::App(_, from, n) => self.tylist.slice(from as usize, n as usize),
            _ => &[],
        };
        let fields = self.fields.slice(adt.f0 as usize, adt.nf as usize).iter();
        let is_it: Vec<bool> = fields.map(|field| self.subst(field.ty, args) == part).collect();
        let written = crate::sizeless::written_fields(self, adt);
        let label = "required by this field";
        written
            .into_iter()
            .zip(is_it)
            .filter(|(_, is_it)| *is_it)
            .map(|(place, _)| Labelled { label: label.into(), ..place })
            .collect()
    }
    /// "required for `A` to implement `B`", with the impl if that is of this program.
    fn need_of_impl(&self, goal: Goal) -> Remark {
        let of = &self.traits[goal.tr];
        let args = self.trargs(goal.tr, &goal.args);
        let given: Vec<String> = self
            .written_args(goal.tr, args[0], &args[1..])
            .iter()
            .map(|ty| self.tyname(*ty))
            .collect();
        let of = format!("{}{}", self.name(of.name), crate::wording::listed(&given));
        let text = format!("required for `{}` to implement `{of}`", self.tyname(args[0]));
        let asker = crate::fx::with_kept(self, false, |fx| unless_wrong(|| fx.place_of_need(goal.tr, args[0], &of)));
        Remark { level: "note", text, ..asker.flatten().unwrap_or_default() }
    }
    /// Is it another type, and no number, that lacks what `all` would need for trait `tr`?
    #[cold]
    pub fn lacks_within(&self, tr: TraitId, all: Ty, env: &[Bound]) -> bool {
        let why = self.innermost(tr, all, env);
        let is_number = [t::I32, t::F64].iter().any(|number| has_within(self, why.goal.args, *number));
        !why.steps.is_empty() && !is_number
    }
    /// The bound at the bottom of `all: first`, which does not hold.
    #[cold]
    pub fn innermost(&self, first: TraitId, all: Ty, env: &[Bound]) -> Innermost {
        let mut steps = vec![];
        let (mut tr, mut args) = (first, all);
        for _ in 0..32 {
            if args.is_local() || self.hasj(args) {
                break;
            }
            let me = self.trargs(tr, &args)[0];
            let next = match self.failing_bound(tr.into(), args, env) {
                // The caller asks about a trait.
                Some(bound) => {
                    let bound = bound.and_then(|b| Some((b.tr.as_trait()?, b.args)));
                    steps.extend(bound.map(|_| Step::Impl(Goal { tr, args })));
                    bound
                }
                None if tr <= CLONE || self.is_auto(tr) => {
                    let lent = self.lent_part(tr, me);
                    if let Some(next) = lent {
                        steps.push(if next.tr == tr {
                            Step::Within(me)
                        } else {
                            Step::Impl(Goal { tr, args })
                        });
                        (tr, args) = (next.tr, next.args);
                        continue;
                    }
                    let parts = self.held(tr, me, env).into_iter();
                    let part = parts.into_iter().find(|part| !self.follows(tr.into(), *part, env, 0));
                    let is_derived = tr <= CLONE && matches!(self.tys[me.base()], Tk::App(..));
                    steps.extend(part.map(|_| {
                        if is_derived {
                            Step::Impl(Goal { tr, args })
                        } else {
                            Step::Within(me)
                        }
                    }));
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
        if tr != first && !args.is_local() {
            let (mut asked, found) = (me(first, all), me(tr, args));
            let same = asked == found;
            while is_ptr(asked) && self.deref(asked).0 <= MUTREF {
                asked = self.deref(asked).1;
            }
            if same || asked == found {
                steps.reverse();
                let root = Some(Goal { tr: first, args: all });
                return Innermost { goal: Goal { tr, args }, steps, root };
            }
        }
        steps.reverse();
        Innermost { goal: Goal { tr, args }, steps, root: None }
    }
    /// The bound that keeps the only impl for `args` from being one. None if there is no such impl, `Some(None)` if
    /// there are several or it says no.
    fn failing_bound(&self, tr: Asks, args: Ty, env: &[Bound]) -> Option<Option<Bound>> {
        let mut found = None;
        for i in self.all(&self.timpls) {
            let im = &self.timpls[i];
            if im.tr != tr.expect_trait() || im.part {
                continue;
            }
            let mut with = vec![Ty::NONE; im.np as usize];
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
            if found.is_some() || im.neg || with.contains(&Ty::NONE) {
                return Some(None);
            }
            let fails = |b: &Bound| b.tr.is_trait() && !self.hasj(b.args) && !self.follows(b.tr, b.args, env, 0);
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
    /// What `Send` or `Sync` asks of the type behind the reference `ty`: a shared one needs `Sync` there.
    fn lent_part(&self, tr: TraitId, ty: Ty) -> Option<Goal> {
        let (kind, inner) = if is_ptr(ty) { self.deref(ty) } else { return None };
        if !matches!(kind, REF | MUTREF) || !self.is_auto(tr) {
            return None;
        }
        let sync = self
            .all(&self.traits)
            .find(|i| self.is_auto(*i) && self.name(self.traits[*i].name) == "Sync")?;
        let is_send = self.name(self.traits[tr].name) == "Send";
        let tr = if kind == REF && is_send { sync } else { tr };
        (!self.holds(tr.into(), inner, 0)).then_some(Goal { tr, args: inner })
    }
    /// What a value of type `ty` holds, all of which must have trait `tr`.
    fn held(&self, tr: TraitId, ty: Ty, env: &[Bound]) -> Vec<Ty> {
        if mods(ty) != 0 {
            return vec![];
        }
        let list = |from: List| self.list(from).to_vec();
        match self.tys[ty] {
            Tk::Tuple(from) => list(from),
            Tk::Array(part, _) | Tk::Slice(part) if tr > CLONE => vec![part],
            // It has a field of it as far as this is asked.
            Tk::App(a, from) if self.is_lang(a, La::PHANTOM) => list(from),
            // What is derived asks it of the arguments.
            Tk::App(a, from) if tr <= CLONE => {
                let derives = self.adts[a].derive >> tr.bits() & 1 != 0;
                let args = list(from);
                // Where the fields have the trait anyway, only what is derived is to blame.
                let adt = &self.adts[a];
                let fields = self.fields.slice(adt.f0 as usize, adt.nf as usize);
                let needed = fields
                    .iter()
                    .any(|field| !self.follows(tr.into(), self.subst(field.ty, &args), env, 0));
                if derives && needed {
                    args
                } else {
                    vec![]
                }
            }
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if tr > CLONE => {
                let args = if let Some(Tk::App(_, from)) = self.itself(ty) {
                    list(from)
                } else {
                    vec![]
                };
                let adt = &self.adts[a];
                self.fields
                    .slice(adt.f0 as usize, adt.nf as usize)
                    .iter()
                    .map(|field| self.subst(field.ty, &args))
                    .collect()
            }
            Tk::Closure(c, args) if self.coro(ty).is_none() => {
                let clo = &self.clos[c];
                let captures = list(clo.caps);
                captures.into_iter().map(|part| self.subst(part, self.tuple_of(args))).collect()
            }
            _ => vec![],
        }
    }
}

/// Is the value at `at` an argument of a call?
fn is_argument(g: &G, at: u32) -> bool {
    let is_argument = unless_wrong(|| {
        let value = crate::around::Value::around(g, at);
        crate::around::around_argument(g, &value).is_some_and(|open| spans::ends_operand(g.tok(open - 1)))
    });
    is_argument == Some(true)
}

/// A value given to a call lacks a trait that a reference to it has: rustc says that then, of the impl that asks for
/// what is missing, and proposes the reference. `why.goal` is that from then on.
#[cold]
pub fn borrowed_instead(g: &G, site: Written, why: &mut Innermost, env: &[Bound]) -> Option<&'static str> {
    let at = site.token().filter(|at| *at < crate::X0)?;
    if !is_argument(g, at) || why.goal.args.is_local() {
        return None;
    }
    let asked = match why.steps.first() {
        Some(Step::Impl(goal)) => *goal,
        Some(Step::Within(_)) => return None,
        None => why.goal,
    };
    // Of these every reference has the first two, and nobody means that.
    let name = g.name(g.traits[asked.tr].name);
    if why.steps.is_empty() && (asked.tr <= CLONE || ["Unpin", "Sized", "Send"].contains(&name)) {
        return None;
    }
    let args = g.trargs(asked.tr, &asked.args).to_vec();
    if args.iter().any(|ty| ty.is_local()) {
        return None;
    }
    let holds_as = |kind: u32| {
        let mut args = args.clone();
        args[0] = g.ptr_to(args[0], kind);
        let args = if args.len() == 1 {
            args[0]
        } else {
            g.intern_tuple(&args)
        };
        g.follows(asked.tr.into(), args, env, 0)
    };
    let sign = if holds_as(REF) {
        "&"
    } else if holds_as(MUTREF) {
        "&mut "
    } else {
        return None;
    };
    (why.goal, why.root) = (asked, None);
    Some(sign)
}

/// Of a value like `Some((1, a))` given to a call the part that lacks the trait, if the value is written there: what
/// the impls ask of the arguments of its type leads to it.
#[cold]
pub fn inner_value(g: &G, site: Written, why: &Innermost) -> Option<u32> {
    let argument = site.token().filter(|at| *at < crate::X0)?;
    // Not the type in `f::<&T>()`.
    if !is_argument(g, argument) {
        return None;
    }
    let me = |goal: &Goal| g.trargs(goal.tr, &goal.args)[0];
    let mut value = argument;
    for (i, step) in why.steps.iter().enumerate().rev() {
        let Step::Impl(whole) = step else { break };
        let part = match i.checked_sub(1).map(|i| &why.steps[i]) {
            Some(Step::Impl(goal)) => me(goal),
            Some(Step::Within(ty)) => *ty,
            None => me(&why.goal),
        };
        value = part_of_value(g, value, me(whole), part);
    }
    (value != argument).then_some(value)
}

/// Is `ty` the type `part`, or one with that in it?
fn has_within(g: &G, ty: Ty, part: Ty) -> bool {
    if ty == part {
        return true;
    }
    if mods(ty) != 0 {
        return has_within(g, g.deref(ty).1, part);
    }
    match g.tys[ty] {
        Tk::App(_, from, n) | Tk::Tuple(from, n) => g
            .tylist
            .slice(from as usize, n as usize)
            .iter()
            .any(|ty| has_within(g, *ty, part)),
        Tk::Slice(of) | Tk::Array(of, _) => has_within(g, of, part),
        _ => false,
    }
}

/// The value of type `part` in the value at `value`, which is of type `whole`: as far as it is written, and as only one
/// place can be meant.
fn part_of_value(g: &G, value: u32, whole: Ty, part: Ty) -> u32 {
    if whole == part {
        return value;
    }
    let inner = unless_wrong(|| next_part(g, value, whole, part)).flatten();
    inner.map_or(value, |inner| part_of_value(g, inner.value, inner.ty, part))
}

/// A value within another one, by its first token.
struct Inner {
    value: u32,
    ty: Ty,
}

/// The same one step further in.
fn next_part(g: &G, value: u32, whole: Ty, part: Ty) -> Option<Inner> {
    if mods(whole) != 0 {
        let is_lent = g.tok(value) == k::AND;
        let value = value + 1 + u32::from(g.tok(value + 1) == kw(s::MUT));
        return is_lent.then(|| Inner { value, ty: g.deref(whole).1 });
    }
    let only = |types: &[Ty]| {
        let mut found = (0..types.len()).filter(|i| has_within(g, types[*i], part));
        found.next().filter(|_| found.next().is_none())
    };
    let elements = |open: u32| spans::list(g, open + 1, open + g.tok(open).payload());
    match g.tys[whole] {
        Tk::Tuple(from, n) if g.tok(value).kind() == k::LP => {
            let types = g.tylist.slice(from as usize, n as usize);
            let index = only(types)?;
            Some(Inner { value: *elements(value).get(index)?, ty: types[index] })
        }
        Tk::App(adt, from, n) => {
            let args = g.tylist.slice(from as usize, n as usize);
            let index = only(args)?;
            let open = spans::bracket_behind_path(g, value);
            let name = (value..open).rev().find(|q| g.tok(*q).kind() == k::IDENT)?;
            let fields = spans::fields_by_name(g, &g.adts[adt], g.tok(name).payload())?;
            let first = fields.start;
            let is_param = |param: u32| param == index as u32;
            let mut of_param = fields.filter(|i| g.mentions(g.fields[*i as usize].ty, &is_param));
            let field = of_param.next().filter(|_| of_param.next().is_none())?;
            let at = match g.tok(open).kind() {
                k::LP => elements(open).get((field - first) as usize).copied(),
                k::LC => spans::value_of_field(g, open, g.fields[field as usize].name),
                _ => None,
            };
            Some(Inner { value: at?, ty: g.subst(g.fields[field as usize].ty, args) })
        }
        _ => None,
    }
}
