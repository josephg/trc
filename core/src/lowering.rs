//! The way of a body: `core/body` reads and checks it through the door, `core/borrows` looks at its moves and borrows,
//! and `core/lower` writes its instructions. What can't be compiled yet has a name and is an
//! error, in std as in a program. For the few fns of std that are left out see `LACKING` in enter.rs.
use super::*;
use crate::door::FnRow;
use derust_body::code as lc;
use derust_body::door::Door;
use derust_body::problem::Missing;
use derust_body::token::{Literal, Symbol};
use derust_borrows::Rules;
use derust_lower::ir as li;
use derust_lower::{
    CallBy as By, Callee, Check, Class, Constants, Convention, Rest, Ends, Field, ForeignAbi, Form, FormatArg, Glue,
    Intrinsic, Known, LastField, Lowerer, Ordering, Overflow, Passing, Refused, Routine, Row, Setting, Soft, Sum, Tags,
    Tail, Target, Tells, Unary, Unsized, Variant, Wanted,
};
use derust_traits::items::{CoroutineKind, ParamKind};
use derust_traits::term::Settled;
use derust_traits::{
    ids,
    term::{Kind, Term},
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[path = "lowering/assembly.rs"]
pub mod assembly;
#[path = "lowering/closures.rs"]
mod closures;
#[path = "lowering/constness.rs"]
mod constness;
#[path = "lowering/destructors.rs"]
mod destructors;
#[path = "lowering/flatten.rs"]
mod flatten;
#[path = "lowering/form.rs"]
mod form;
#[path = "lowering/made.rs"]
pub(super) mod made;
#[path = "lowering/target.rs"]
mod target;
#[path = "lowering/unfold.rs"]
mod unfold;

/// The text of a declaration for the reader of types, with its macros expanded; or what it lacks for that, and where.
/// `expander`: one that has expanded nothing yet, for the next one.
pub fn text_of_declaration<'g>(
    g: &'g G,
    expander: &mut Option<X<'g>>,
    module: ModId,
    of: std::ops::Range<u32>,
    text: &mut derust_body::token::Text,
) -> Result<(), (derust_body::problem::Missing, u32)> {
    let start = of.start;
    match unfold::Unfolder::declaration(g, expander, module, of, text) {
        Ok(()) => Ok(()),
        Err(NotTaken::Lacks(what, at)) => Err((what, at)),
        Err(_) => Err((derust_body::problem::Missing::Macro, start)),
    }
}
use unfold::{Of, Unfolder};

type Asks<X> = Result<X, Refused>;

/// Why a body is not compiled.
#[derive(Clone, PartialEq, Debug)]
pub enum NotTaken {
    /// The door can't show it.
    NotShown(crate::door::NotShown),
    /// The crate has no `core` with the items that the reader knows by their paths.
    NoCore,
    /// A constant or `const fn` does what only the running program can. With the place of each.
    NotConst(Vec<(u32, Option<u16>, String)>),
    /// With its place.
    Lacks(Missing, u32),
    /// `core/lower` can't write it; if it has one, the name of the fn that it is about.
    Refused(Refused, String),
    /// It has errors.
    Wrong(Vec<lc::Error>),
    /// What the borrow checker says, each with its token.
    Borrows(Vec<(u32, Option<u16>, String)>),
}
impl NotTaken {
    /// The construct that can't be compiled yet, in words.
    fn words(&self) -> String {
        let of = |name: String| {
            let mut words = String::new();
            for c in name.chars() {
                if c.is_ascii_uppercase() && !words.is_empty() {
                    words.push(' ');
                }
                words.push(c.to_ascii_lowercase());
            }
            words
        };
        match self {
            NotTaken::NotShown(what) => of(format!("{what:?}")),
            NotTaken::Lacks(what, _) => of(format!("{what:?}")),
            NotTaken::Refused(what, detail) if detail.is_empty() => of(format!("{what:?}")),
            NotTaken::Refused(what, detail) => format!("{} ({detail})", of(format!("{what:?}"))),
            NotTaken::Wrong(errors) => errors
                .first()
                .map_or(String::new(), |error| format!("called wrong: {}", error.wrong.words())),
            NotTaken::Borrows(faults) => faults
                .first()
                .map_or(String::new(), |fault| format!("called wrong: {}", fault.2)),
            other => of(format!("{other:?}")),
        }
    }
}
/// Whether the borrow checker looks at loans and lifetimes, and whether a loan counts only on the ways on which it was
/// made, the rule that rustc has on nightly. See `opts::loans`.
static LOANS: AtomicBool = AtomicBool::new(true);
static POLONIUS: AtomicBool = AtomicBool::new(false);
pub fn set_loans(rules: Option<Rules>) {
    LOANS.store(rules.is_some(), Relaxed);
    POLONIUS.store(rules == Some(Rules::Polonius), Relaxed);
}
/// What the new way keeps from one body to the next.
pub struct Core<'g> {
    reader: derust_body::Worker<'g, G>,
    /// What it knows of types stays from body to body. In a generic one that hangs on its bounds: whether there is
    /// something to drop, or what `T::Item` is. So such a body gets a new one.
    lowerer: Lowerer,
    checked: Checked,
    text: derust_body::token::Text,
}
/// A body that is right: all that its instructions are made of, in whatever form somebody wants them, see `BodyForm`.
#[derive(Clone, Default)]
pub struct Checked {
    code: lc::Code,
    /// The `asm!`s in it.
    assemblies: Vec<assembly::Assembly>,
    /// Of a constant: what is in its value.
    has: Holds,
}
/// Who has written the text of a body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WrittenBy {
    User,
    /// It is made, see `made.rs`.
    Derust,
}
/// By reason, how many bodies are not compiled, and how many are: for `-Z core=tell`.
#[derive(Default)]
pub struct Tally(std::sync::Mutex<std::collections::BTreeMap<String, u32>>);
impl Tally {
    fn add(&self, is: &Result<(), NotTaken>) {
        let name = is.as_ref().map_or_else(NotTaken::words, |()| "taken".into());
        *self.0.lock().unwrap().entry(name).or_default() += 1;
    }
    /// A line for each.
    pub fn told(&self) -> String {
        let all = self.0.lock().unwrap();
        all.iter().map(|(name, count)| format!("core: {count} {name}\n")).collect()
    }
}

impl<'g> Fx<'g> {
    /// Reads the text of `f` and writes its instructions into `Fx::b`. All that stands before the text is done:
    /// `Fx::b` knows its result and its checks.
    pub(super) fn text_of_body(&mut self, f: FnId) {
        let g = self.g;
        let done = self.by_core(f);
        if g.core_tells == crate::opts::CoreTells::Counts {
            g.core_tally.add(&done);
        }
        if let Err(why) = done {
            self.refuse(g.fns[f].body(), why)
        }
    }
    /// The body at `at` can't be compiled.
    fn refuse(&mut self, at: u32, why: NotTaken) -> ! {
        let errors: Vec<CompileError> = match &why {
            NotTaken::Wrong(errors) => errors
                .iter()
                .filter(|error| error.wrong != derust_body::problem::Wrong::InConstant)
                .map(|error| said(error.at, &crate::door::declared::words_of(self.g, error.wrong), error.wrong.code()))
                .collect(),
            NotTaken::NotConst(faults) => faults.iter().map(|(at, code, words)| said(*at, words, *code)).collect(),
            NotTaken::Borrows(faults) => faults.iter().map(|(at, code, words)| said(*at, words, *code)).collect(),
            NotTaken::Lacks(what, at)
                if let Some((_, code, words)) = what.needs_feature().filter(|needs| !self.g.feature(needs.0)) =>
            {
                vec![CompileError::new(*at, words).with_code(code)]
            }
            _ => {
                let at = if let NotTaken::Lacks(_, at) = why { at } else { at };
                vec![CompileError::not_yet(at, &why.words())]
            }
        };
        if errors.is_empty() {
            CompileError::echo().raise()
        }
        CompileError::all(errors).expect("there is one").raise()
    }
    fn by_core(&mut self, f: FnId) -> Result<(), NotTaken> {
        let g = self.g;
        let fun = &g.fns[f];
        self.can_be_read()?;
        if g.broken.peek() && (fun.code.get() == FnCode::Derived || !crate::decls::has_readable_bodies(g)) {
            CompileError::echo().raise()
        }
        let body = g.can_enter(f).map_err(NotTaken::NotShown)?;
        let mut core = self.core();
        if let Some(checked) = g.checked.there(&f) {
            self.not_broken();
            return self.lowered(core, checked, body);
        }
        crate::lint::OfBody::again();
        // What it makes belongs to no form.
        let checking = (f < g.base.fns).then(|| crate::pre::Reading::body(f.bits(), crate::pre::CHECK, None));
        let open = fun.body();
        let whose = Of { body, module: fun.module, open: Some(open), is_const: fun.konst };
        let params = Door::body(g, body).params.iter().map(|param| param.pattern.clone());
        let made = g.made_body(f);
        let by = if made.is_some() { WrittenBy::Derust } else { WrittenBy::User };
        match made {
            // rustc says of what a derive wrote that it stands at the trait's name.
            Some(made) => made.tokens(
                g,
                if fun.code.get() == FnCode::Derived {
                    g.derive_of(f)
                } else {
                    open
                },
                &mut core.text,
            ),
            None => Unfolder::unfold(
                g,
                &mut self.x,
                whose,
                open..g.behind_tree(open),
                params,
                &mut core.text,
                &mut core.checked.assemblies,
            )?,
        }
        if let Err(why) = self.check(&mut core, body, by) {
            self.core = Some(core);
            return Err(why);
        }
        drop(checking);
        let checked = std::mem::take(&mut core.checked);
        let done = self.lowered(core, &checked, body);
        if done.is_ok() && self.has_other_forms(f) {
            // Of another thread that was quicker it is the same.
            g.checked.get(f, || checked.clone());
        }
        if let Some(core) = &mut self.core {
            core.checked = checked
        }
        done
    }
    /// May somebody want the body of `f` in another form, too?
    fn has_other_forms(&self, f: FnId) -> bool {
        let fun = &self.g.fns[f];
        let is_open = |b: &Body| !b.open.borrow().is_empty();
        let is_other = self.cread || self.made_for.is_some();
        is_other
            || fun.konst
            || fun.is_generic() && self.g.relaxed_of(f) != 0
            || is_open(&self.b)
            || self.pclos.iter().any(|closure| is_open(&closure.body))
    }
    /// Writes the instructions of the constant expression with the text `of` into `Fx::b`, whose local 0 gets the
    /// value, of type `ty`. It belongs to the item that this has entered. The value, if it is a known number.
    pub(super) fn text_of_const(&mut self, of: std::ops::Range<u32>, ty: Ty) -> Option<i64> {
        let at = of.start;
        if let Err(why) = self.constant_by_core(of, ty) {
            self.refuse(at, why)
        }
        None
    }
    fn constant_by_core(&mut self, of: std::ops::Range<u32>, ty: Ty) -> Result<(), NotTaken> {
        let g = self.g;
        self.can_be_read()?;
        let names: Vec<_> = self
            .psc
            .iter()
            .map(|(name, is, of)| (*name, *is, (*of != cgen::NO_CONST).then_some(*of)))
            .collect();
        let body = g.enter_constant(crate::door::Constant {
            toks: of.clone(),
            ty,
            module: self.module,
            self_ty: self.self_ty,
            names: &names,
            bounds: &self.env,
            own: crate::door::Around { of_trait: self.trown, of_impl: self.own.map(|tr| (tr, self.owna)) },
        });
        let mut core = self.core();
        let whose = Of { body, module: self.module, open: None, is_const: true };
        Unfolder::unfold(g, &mut self.x, whose, of, std::iter::empty(), &mut core.text, &mut core.checked.assemblies)?;
        self.b.clear();
        self.written(core, body, WrittenBy::User)
    }
    /// The same for the text of a constant that stands in a body, which has been expanded with that.
    pub fn expanded_const(&mut self, at: u32, body: derust_body::items::BodyId, text: &mut derust_body::token::Text) {
        let mut core = self.core();
        std::mem::swap(&mut core.text, text);
        if let Err(why) = self.written(core, body, WrittenBy::User) {
            self.refuse(at, why)
        }
    }
    /// The body with the text `made` that takes and gives these types, and belongs to no item. If there are parameters
    /// in the types, `of` has what stands for them, and which bounds they meet: a type of another body is known to the
    /// reader only so.
    pub(super) fn text_of_made(
        &mut self,
        params: &[Ty],
        ret: Ty,
        made: &made::Made,
        of: (&[Ty], &[Bound]),
        at: Option<u32>,
    ) {
        let g = self.g;
        self.reset();
        (self.inbody, self.gener, self.ret, self.b.ret) = (true, false, ret, ret);
        // It is in no module, so it may name what is private.
        self.p = 0;
        (self.b.cabi, self.b.lib) = (false, g.libopt as u8 * crate::pre::OPT);
        if let Err(why) = self.can_be_read() {
            self.refuse(0, why)
        }
        let unsized_ = of.0.iter().take(64).enumerate().filter(|(_, ty)| g.no_size(**ty));
        let unsized_ = unsized_.fold(0, |all, (n, _)| all | 1 << n);
        let body = g.enter_made(params, ret, &made.names, (of.0.len() as u32, unsized_, of.1));
        self.made_for = Some(g.intern_tuple(of.0)).filter(|_| !of.0.is_empty());
        self.ret = self.nz(self.as_made_for(ret));
        self.b.ret = self.ret;
        let done = guard(|| {
            let mut core = self.core();
            // Most stand nowhere. That is for looking at what is around a token.
            const AT: u32 = 8;
            made.tokens(g, at.unwrap_or(AT), &mut core.text);
            if let Err(why) = self.written(core, body, WrittenBy::Derust) {
                crate::fail::internal(format!("a body that derust has made itself, `{}`: {}", made.text, why.words()))
            }
            self.finish()
        });
        // The next body is not for these arguments.
        self.made_for = None;
        done.unwrap_or_else(|error| error.raise())
    }
    fn can_be_read(&self) -> Result<(), NotTaken> {
        let g = self.g;
        if !g.has_door() {
            return Err(NotTaken::NoCore);
        }
        Ok(())
    }
    /// An error in a declaration that the body names leaves by a panic. Then this one is not used again.
    fn core(&mut self) -> Box<Core<'g>> {
        let g = self.g;
        self.core.take().unwrap_or_else(|| {
            let mut reader = derust_body::Worker::new(g);
            reader.note_nothing();
            reader.tell(derust_body::told::Tells::All);
            Box::new(Core {
                reader,
                lowerer: Lowerer::default(),
                checked: Default::default(),
                text: Default::default(),
            })
        })
    }
    /// Checks the text that `core` has for `body`, and writes its instructions.
    fn written(&mut self, mut core: Box<Core<'g>>, body: derust_body::items::BodyId, by: WrittenBy) -> Result<(), NotTaken> {
        if let Err(why) = self.check(&mut core, body, by) {
            self.core = Some(core);
            return Err(why);
        }
        let checked = std::mem::take(&mut core.checked);
        let done = self.lowered(core, &checked, body);
        if let Some(core) = &mut self.core {
            core.checked = checked
        }
        done
    }
    /// Nobody will run it, but for a constant that something else needs.
    fn not_broken(&self) {
        if self.g.broken.peek() && !self.kctx {
            CompileError::echo().raise()
        }
    }
    /// Checks the text that `core` has for `body`, which goes to `core.checked`. That hangs on nothing but the text and
    /// the declarations.
    fn check(&mut self, core: &mut Core<'g>, body: derust_body::items::BodyId, by: WrittenBy) -> Result<(), NotTaken> {
        let g = self.g;
        let tells = g.core_tells == crate::opts::CoreTells::Facts && by == WrittenBy::User && g.is_own_body(body);
        let mut facts = tells.then(derust_body::facts::Facts::default);
        let checked = core.reader.check_text(body, &mut core.text, facts.as_mut());
        let later = checked.later.to_vec();
        core.checked.has = Holds::CELL.when(checked.has.cell).and(Holds::DROP.when(checked.has.drops));
        match checked.verdict {
            lc::Verdict::Code(_) => {}
            lc::Verdict::Missing(what, at) => return Err(NotTaken::Lacks(what, at)),
            lc::Verdict::Wrong(errors) => return Err(NotTaken::Wrong(errors.to_vec())),
        }
        let lints = checked.lints.to_vec();
        let unstable = checked.unstable.to_vec();
        core.checked.code = core.reader.take_code(std::mem::take(&mut core.checked.code));
        if let Some(facts) = &facts {
            print!("{}", crate::door::facts::lines(g, facts, &core.checked.code));
        }
        let row = Door::body(g, body);
        let params = &*row.generics.kinds;
        let rules = if POLONIUS.load(Relaxed) {
            Rules::Polonius
        } else {
            Rules::Nll
        };
        // A body of another crate was looked at when that was compiled.
        let of_loans = (LOANS.load(Relaxed) && g.is_own_body(body)).then_some(body);
        let faults = derust_borrows::check_at(g, of_loans, &core.checked.code, rules, |n| core.reader.place(n));
        if !faults.is_empty() {
            // What a header leaves out no body can keep to.
            let has_wrong_header = |f: FnId| {
                let f = &g.fns[f];
                g.is_wrong_within(f.sig..if f.has_body() { f.body() } else { f.sig })
            };
            if self.cur.is_some_and(has_wrong_header) {
                CompileError::echo().raise()
            }
            let words =
                |fault| derust_borrows::words::words(g, &crate::door::survey::Called { g }, &core.checked.code, fault);
            let told = faults.iter().map(|fault| (fault.at, fault.what.code(), words(fault)));
            return Err(NotTaken::Borrows(told.collect()));
        }
        // Those of std are right.
        if !self.of_lib() {
            let by_hand = unstable.into_iter().filter(|(_, at)| crate::stability::by_hand(g, *at));
            let words = |feature| format!("use of unstable library feature `{}`", g.text_for_body(feature));
            if let Some(wrong) = CompileError::all(by_hand.map(|(feature, at)| CompileError::new(at, words(feature)))) {
                wrong.raise();
            }
            let (env, reader) = (row.env, &core.reader);
            let wrong = g.wrong_transmute(&core.checked.code, params, env, |n| reader.place(n), &mut |ty| self.with_items(ty));
            let wrong = wrong.or_else(|| g.borrow_of_packed(&core.checked.code, params, env, |n| reader.place(n)));
            if let Some(wrong) = wrong {
                wrong.raise();
            }
            if g.growing.peek() {
                let head = self.cur.map_or(0, |f| g.fns[f].sig);
                let code = &core.checked.code;
                let wrong = crate::growing::endless_drops(g, code, head, &mut |ty| self.with_items(ty));
                if let Some(wrong) = wrong {
                    wrong.raise()
                }
            }
            let here = crate::door::std_calls::Place { env: row.env, place: &|n| core.reader.place(n) };
            g.look_at_std_calls(&core.checked.code, &here);
            g.look_at_habits(&core.checked.code, self.cur, &here);
            // rustc finds these while it makes code, so `cargo check` is silent about them.
            if !g.codeless {
                g.look_at_known_panics(&core.checked.code, here.place);
            }
            g.unstable_callee(&core.checked.code, |n| core.reader.place(n));
            let begins = row.toks.start;
            // What derust has written itself names fns that nobody else could, as `mod tests { #[test] fn .. }`.
            let private = g.private_type_of_body(&core.checked.code, self.module, begins, |n| core.reader.place(n));
            if let Some((at, a)) = private.filter(|_| by == WrittenBy::User) {
                g.private_type(at, a).raise();
            }
        }
        if !self.of_lib() && g.lint.wants(crate::lint::l::unused_mut) {
            for local in derust_borrows::needless::needless_mut(g, &core.checked.code) {
                let at = core.checked.code.locals[local.index()].at;
                if at != 0 {
                    let msg = "variable does not need to be mutable";
                    crate::fx::denied::found(g, at, crate::lint::l::unused_mut, msg);
                }
            }
        }
        for (lint, at) in lints {
            self.tell_lint(lint, at);
        }
        self.not_broken();
        let reader = &core.reader;
        if (self.kctx || self.cur.is_some_and(|f| g.fns[f].konst)) && !self.of_lib() {
            let errors = self.not_const(&core.checked.code, row.env, |at| reader.place(at));
            if !errors.is_empty() {
                return Err(NotTaken::NotConst(errors));
            }
        }
        for at in core.checked.code.fns.iter_mut().flat_map(|f| &mut f.at) {
            // What macros wrote is only there while the body is read, but instances are made later.
            *at = match reader.place(*at) {
                place if place < crate::load::X0 => place,
                place => g.callpos(place),
            };
        }
        g.ask_later(&later);
        Ok(())
    }
    /// Writes the instructions of a body as `Fx` says that they are wanted: for certain arguments, for constants.
    fn lowered(&mut self, mut core: Box<Core<'g>>, checked: &Checked, body: derust_body::items::BodyId) -> Result<(), NotTaken> {
        let g = self.g;
        let Checked { code, assemblies, has } = checked;
        self.has = *has;
        let row = Door::body(g, body);
        // Whether its value lends what may be changed shows in that.
        self.cmut = self.cmode && !self.of_lib() && self.lends_changeable(code);
        self.drops_on();
        let before = (self.opqs, self.gener);
        let mut own;
        let lowerer = if row.generics.kinds.is_empty() {
            &mut core.lowerer
        } else {
            own = Lowerer::default();
            &mut own
        };
        if self.wants_no_instructions(code, assemblies) {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            self.dead = true;
            self.core = Some(core);
            return Ok(());
        }
        let done = self
            .lower(lowerer, code, row, assemblies)
            .map_err(|(why, detail)| NotTaken::Refused(why, detail));
        if done.is_err() {
            (self.opqs, self.gener) = before;
            self.pclos.clear();
            self.iconsts.clear();
            // The numbers of its closures will be those of others, and it has noted what they are.
            core.lowerer = Lowerer::default();
        }
        self.core = Some(core);
        done
    }
    #[cold]
    fn tell_lint(&self, lint: derust_body::lints::Lint, at: u32) {
        use crate::fx::denied::found;
        use crate::lint::l;
        use derust_body::lints::Lint;
        let g = self.g;
        match lint {
            Lint::NumberTooLarge(ty) => {
                crate::fx::denied::found(g, at, l::overflowing_literals, format!("literal out of range for `{ty}`"))
            }
            Lint::Unread { is_assigned, .. } => g.lint.note_variable(g, at, false, is_assigned),
            Lint::Unreached(what) if at < crate::load::X0 => {
                found(g, at, l::unreachable_code, format!("unreachable {what}"))
            }
            Lint::Unreached(_) => {}
            Lint::UnreachedPattern => found(g, at, l::unreachable_patterns, "unreachable pattern"),
            Lint::StaticLent { mutable } => {
                let kind = if mutable { "mutable" } else { "shared" };
                found(g, at, l::static_mut_refs, format!("creating a {kind} reference to mutable static"))
            }
            Lint::ThroughNull { ty, by } => {
                if by.is_none_or(|by| g.gives_null(by)) && !g.takes_no_room(ty) {
                    found(g, at, l::deref_nullptr, "dereferencing a null pointer")
                }
            }
            Lint::PointerIntoTemporary { ty, by } => {
                if let Some(ty) = g.pointer_into(ty, by) {
                    let msg = format!(
                        "this creates a dangling pointer because temporary `{ty}` is dropped at end of statement"
                    );
                    found(g, at, l::dangling_pointers_from_temporaries, msg)
                }
            }
            Lint::OnlyReference { ty, by } => {
                if let Some(msg) = g.gives_reference(ty, by) {
                    found(g, at, l::suspicious_double_ref_op, msg)
                }
            }
            Lint::RangesMeet => {
                let msg = "multiple patterns overlap on their endpoints";
                found(g, at, l::overlapping_range_endpoints, msg)
            }
            Lint::RangesApart { ty, is_last } => {
                let name = crate::door::erased::Eraser::new(g).of(ty, &mut |ty| ty).ok();
                let msg = match name.filter(|ty| is_last && !matches!(*ty, t::USIZE | t::ISIZE)) {
                    Some(ty) => format!("exclusive range missing `{}::MAX`", g.tyname(ty)),
                    None if is_last => return,
                    None => "multiple ranges are one apart".into(),
                };
                found(g, at, l::non_contiguous_range_endpoints, msg)
            }
            Lint::LentUnasked => {
                let msg = "implicit autoref creates a reference to the dereference of a raw pointer";
                found(g, at, l::dangerous_implicit_autorefs, msg)
            }
            Lint::Irrefutable("") => found(g, at, l::irrefutable_let_patterns, "unreachable `else` clause"),
            Lint::Irrefutable(what) => found(g, at, l::irrefutable_let_patterns, format!("irrefutable {what}")),
            Lint::NeedlessUnsafe => found(g, at, l::unused_unsafe, "unnecessary `unsafe` block"),
            Lint::OnlyPath { drops } => {
                let msg = if drops {
                    "path statement drops value; use `drop` to say so"
                } else {
                    "path statement with no effect"
                };
                found(g, at, l::path_statements, msg)
            }
            Lint::LetNothing(ty) => g.look_at_let_nothing(ty, at),
            Lint::DroppedResult(what) => found(g, at, l::unused_must_use, format!("unused {what} that must be used")),
            Lint::Dropped { ty, of } => {
                if let Some(msg) = g.unused_value(ty, of) {
                    found(g, at, l::unused_must_use, msg)
                }
            }
            Lint::NamedLikeVariant(adt, n) => {
                let adt = &g.adts[AdtId::at(adt.0)];
                let (variant, ty) = (g.name(g.variants[adt.variants.nth(n)].name), g.name(adt.name));
                let msg =
                    format!("pattern binding `{variant}` is named the same as one of the variants of the type `{ty}`");
                crate::fx::denied::found(g, at, l::bindings_with_variant_name, msg)
            }
        }
    }
    /// A `const { .. }` gets its value as the instructions are written, which may fail, a fn with opaque types tells
    /// what its closures are, and a coroutine what it keeps while it rests. `DERUST_STRICT` has all written: so the tests see what can't be, whoever uses it.
    ///
    /// Of a fn without parameters rustc makes the code in the library, and tells what goes wrong only then: a constant
    /// of an impl or trait that has no value, a type that is too large, what the arguments of a callee or an object
    /// lack, and much that takes an unstable feature. So such a fn is written if it has any of these.
    fn wants_no_instructions(&self, code: &lc::Code, assemblies: &[assembly::Assembly]) -> bool {
        let g = self.g;
        let Some(fun) = self.cur.filter(|_| self.checks_alone && !g.watched).map(|f| &g.fns[f]) else {
            return false;
        };
        let may_fail_later = || {
            let is_for_arguments = |(_, value): &(_, lc::Const)| matches!(value, lc::Const::Item(_, args) if args.len > 0);
            let takes_arguments = |callee: &lc::Callee| !matches!(callee, lc::Callee::Fn { args, .. } if args.len == 0);
            let makes_object = |inst: &lc::Inst| inst.op == lc::Op::Coerce && inst.flags == lc::Coercion::Unsize as u8;
            // `[u8; usize::MAX]`: nothing has asked for its size yet.
            let terms = derust_traits::items::Items::terms(g);
            let is_huge = |ty: Settled| {
                let is_array = terms.kind(ty.term()) == Kind::Array;
                is_array && terms.length_of(terms.children(ty.term())[1]).is_some_and(|n| n >= 1 << 28)
            };
            let types = code.tys.iter().chain(code.locals.iter().map(|local| &local.ty));
            g.bigs.load(Relaxed)
                || types.copied().any(is_huge)
                || !assemblies.is_empty()
                || !g.mac.named.lock().unwrap().is_empty()
                || code.consts.iter().any(is_for_arguments)
                || code.callees.iter().any(takes_arguments)
                || code.fns.iter().any(|f| !f.required.is_empty() || f.insts.iter().any(makes_object))
        };
        fun.opaques.is_none()
            && !code.fns.iter().any(|f| f.is_constant || f.coroutine.is_some())
            && (fun.is_generic() || !may_fail_later())
    }
    /// Does the body make a `&mut`, or a `&` to something with a cell in it?
    fn lends_changeable(&mut self, code: &lc::Code) -> bool {
        let mut types = crate::door::erased::Eraser::new(self.g);
        let borrows = code.fns.iter().flat_map(|f| &f.insts).filter(|inst| inst.op == lc::Op::Borrow);
        let kinds = borrows.map(|inst| (lc::Borrow::of_byte(inst.flags), inst.ty));
        kinds.into_iter().any(|(kind, ty)| {
            let is_shared = matches!(kind, Some(lc::Borrow::Shared | lc::Borrow::RawConst));
            !is_shared
                || types
                    .of(ty.term(), &mut |ty| self.with_items(ty))
                    .is_ok_and(|ty| mods(ty) != 0 && self.g.cells(self.g.deref(ty).1))
        })
    }
    /// Writes the instructions of `code` into `b`, and those of its closures into theirs.
    fn lower(
        &mut self,
        lowerer: &mut Lowerer,
        code: &lc::Code,
        body: &derust_body::items::Body,
        assemblies: &[assembly::Assembly],
    ) -> Result<(), (Refused, String)> {
        let (params, ret) = (&*body.generics.kinds, body.ret.erased);
        self.scope = Some((params.into(), body.env));
        let wanted = Wanted {
            code,
            params,
            ret: Some(ret),
            convention: if self.b.win {
                Convention::Windows
            } else if self.b.cabi {
                Convention::C
            } else {
                Convention::Rust
            },
            rest: match self.cur.map(|f| self.g.fns[f].vari) {
                Some(true) if body.owner == derust_body::items::Owner::Fn => {
                    if self.g.target.arch == crate::target::Arch::X64 && !self.b.win {
                        Rest::InRegisters
                    } else {
                        Rest::OneByOne
                    }
                }
                _ => Rest::No,
            },
            unwinds: self.unw,
            checks_pointers: self.ub,
            // Those of std have been looked at by who made it.
            names_constants: self.g.strict.peek() || !self.of_lib(),
            keeps_dead_branches: self.g.strict.peek(),
            is_initializer: body.owner == derust_body::items::Owner::Const,
            notes_lines: self.g.lines,
            is_interpreted: self.cread || body.owner == derust_body::items::Owner::Const,
        };
        let types = crate::door::erased::Eraser::new(self.g);
        let mut asked = Asked {
            params: params.into(),
            fx: self,
            assemblies,
            types,
            by_number: vec![],
            flags: vec![],
            captures: HashMap::new(),
            detail: String::new(),
        };
        let done = lowerer
            .lower(&mut asked, wanted)
            .map_err(|why| (why, std::mem::take(&mut asked.detail)))?;
        if code.fns.iter().any(|f| f.coroutine.is_some()) {
            asked
                .add_kept(code, done.resting)
                .map_err(|why| (why, std::mem::take(&mut asked.detail)))?
        }
        let (g, flags) = (asked.fx.g, std::mem::take(&mut asked.flags));
        // Of its closures, too, if something in it hangs on flags of the program.
        let asks = self.b.lib & (crate::pre::DEPENDS | crate::pre::ASKS);
        let of_closures = done.bodies.iter_mut().zip(&code.fns).zip(&flags).skip(1);
        let of_closures = of_closures.filter(|((_, f), _)| !f.is_constant);
        let open = self.b.open.get_mut().clone();
        for (closure, ((written, _), flags)) in self.pclos.iter_mut().zip(of_closures) {
            closure.body.clear();
            closure.body.lib = flags | asks;
            // What was noted is for the whole.
            closure.body.open.get_mut().clone_from(&open);
            form::taken(g, &mut closure.body, written);
        }
        form::taken(g, &mut self.b, &mut done.bodies[0]);
        // Its drops are decided.
        self.dead = true;
        if self.names_opaque_types() {
            // What it is, is known when the fn that defines it is read: until then this body is like a generic one.
            (self.opqs, self.gener) = (true, true);
        }
        Ok(())
    }
    /// The body of `FSIZE`, `FALIGN` or `FDROPM`, which tell the size or alignment of a value of type `ty`, or drop
    /// it, by what comes with a pointer to it.
    pub fn by_tail(&mut self, f: FnId, ty: Ty) {
        let g = self.g;
        let what = match f {
            FSIZE => Glue::Size,
            FALIGN => Glue::Align,
            _ => Glue::Drop,
        };
        self.reset();
        (self.inbody, self.gener) = (true, false);
        self.p = 0;
        self.drops_on();
        let mut core = self.core();
        let unwinds = self.unw;
        let mut asked = Asked {
            params: Box::default(),
            fx: self,
            assemblies: &[],
            types: crate::door::erased::Eraser::new(g),
            by_number: vec![],
            flags: vec![],
            captures: HashMap::new(),
            detail: String::new(),
        };
        match core.lowerer.glue(&mut asked, what, ty, unwinds) {
            Ok(body) => form::taken(g, &mut self.b, body),
            Err(why) => crate::fail::internal(format!("the {what:?} of `{}`: {why:?}", g.tyname(ty))),
        }
        self.core = Some(core);
        self.ret = self.b.ret;
        self.dead = true;
        self.finish()
    }
    /// `ty` with what its associated types are, but for those of opaque types: see `G::told_in_time`.
    fn with_items(&mut self, ty: Ty) -> Ty {
        if !self.g.hasj(ty) || self.g.names_opaque_type(ty) {
            return ty;
        }
        // `G::Output` is `[W; N]` where a bound says so.
        let settled = match &self.scope {
            Some((_, env)) if self.g.hasp(ty) => self.g.settled_in(ty, *env),
            _ => ty,
        };
        self.nz(settled)
    }
    fn names_opaque_types(&self) -> bool {
        let g = self.g;
        let is_one = |ty: Ty| g.names_opaque_type(ty);
        let in_body = |b: &Body| {
            b.locals.iter().any(|l| is_one(l.ty))
                || b.gargs.iter().any(|ty| is_one(*ty))
                || b.insts
                    .iter()
                    .any(|i| is_one(i.ty) || i.op().has_type_in_b() && is_one(Ty::of_bits(i.b)))
        };
        in_body(&self.b) || self.pclos.iter().any(|closure| in_body(&closure.body))
    }
}

fn said(at: u32, words: &str, code: Option<u16>) -> CompileError {
    let error = CompileError::new(at, words);
    match code {
        Some(code) => error.with_code(code),
        None => error,
    }
}

/// The compiler as `core/lower` sees it while it writes one body.
struct Asked<'a, 'g> {
    fx: &'a mut Fx<'g>,
    /// Those of its item.
    params: Box<[ParamKind]>,
    /// The `asm!`s of the body.
    assemblies: &'a [assembly::Assembly],
    types: crate::door::erased::Eraser<'g>,
    /// The types of the closures; first `()`, for the body itself.
    by_number: Vec<Ty>,
    /// `Body::lib` of the body and its closures, by number.
    flags: Vec<u8>,
    /// By closure, those of what it holds.
    captures: HashMap<Ty, Vec<Ty>>,
    /// Which fn or type `Refused` is about.
    detail: String,
}
impl Asked<'_, '_> {
    fn type_of(&mut self, term: Term) -> Asks<Ty> {
        let fx = &mut *self.fx;
        // One for certain arguments is written with these from the beginning. They are put in once, as they may have
        // parameters of somebody else in them.
        let is_made_for = fx.made_for.is_some();
        let mut settle = |ty| if is_made_for { ty } else { fx.with_items(ty) };
        let ty = self.types.of(term, &mut settle).map_err(|why| {
            self.detail = format!("{why:?}");
            Refused::Type
        })?;
        let ty = if is_made_for {
            fx.with_items(fx.as_made_for(ty))
        } else {
            ty
        };
        Ok(self.fx.g.told_in_time(ty))
    }
}
