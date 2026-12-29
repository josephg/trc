//! The new way of a body: `core/body` reads and checks it through the door, and `core/lower` writes its instructions.
//! It is asked in `Fx::func1`, for bodies as they are checked. What it can't do yet has a name, and goes to today's
//! reader.
use super::*;
use crate::door::FnRow;
use derust_body::code as lc;
use derust_body::door::Door;
use derust_body::problem::Missing;
use derust_body::token::{Literal, Symbol};
use derust_lower::ir as li;
use derust_lower::{
    CallBy as By, Callee, Check, Class, Constants, Field, Form, FormatArg, Intrinsic, Known, Lowerer, Ordering, Overflow,
    Passing, Refused, Routine, Row, Setting, Soft, Sum, Tags, Tail, Target, Tells, Unary, Variant, Wanted,
};
use derust_traits::items::ParamKind;
use derust_traits::{ids, term::Term};
use std::collections::HashMap;

#[path = "lowering/closures.rs"]
mod closures;
#[path = "lowering/form.rs"]
mod form;
#[path = "lowering/target.rs"]
mod target;
#[path = "lowering/unfold.rs"]
mod unfold;

type Asks<X> = Result<X, Refused>;

/// Why today's reader has read a body.
#[derive(Clone, PartialEq, Debug)]
pub enum NotTaken {
    /// The door can't show it.
    NotShown(crate::door::NotShown),
    /// It calls into C, or C calls it.
    ForeignFn,
    /// A `const fn` that does more than call others and inherent methods that are `const`: drops something, calls a
    /// value or a trait's fn, formats. Whether it may, only today's reader knows.
    MoreThanConst,
    /// For wasm: the instructions come out with numbers of the wrong size.
    SmallAddresses,
    /// The program turns on an unstable feature that the new reader knows nothing of.
    Feature(&'static str),
    Lacks(Missing),
    /// `core/lower` can't write it; if it has one, the name of the fn that it is about.
    Refused(Refused, String),
    /// `panic!` with a single value, as until 2018.
    OldPanic,
    /// It calls a `macro`, which sees names that the body doesn't.
    MacroOfModule,
    /// It has an error. Today's reader finds the words for it.
    Wrong(lc::Error),
    /// The borrow checker refuses it. It still calls valid programs wrong now and then, so today's reader decides, and
    /// has the words.
    Borrows,
}
/// Unstable features whose rules are only in today's reader. std has them on for a few of its bodies, and all the
/// others must be read.
const UNKNOWN_FEATURES: [&str; 10] = [
    "arbitrary_self_types_pointers",
    "extern_types",
    "sized_hierarchy",
    "specialization",
    "splat",
    "trait_alias",
    "transmutability",
    "trivial_clone",
    "try_as_dyn",
    "type_alias_impl_trait",
];

/// Who has read the body that is in `Fx::b`.
#[derive(Clone, PartialEq, Debug)]
pub enum ReadBy {
    Today,
    Core,
    /// Today's reader, as the new one couldn't.
    Instead(NotTaken),
}
/// What the new way keeps from one body to the next.
pub struct Core<'g> {
    reader: derust_body::Worker<'g, G>,
    /// What it knows of types stays from body to body. In a generic one that hangs on its bounds: whether there is
    /// something to drop, or what `T::Item` is. So such a body gets a new one.
    lowerer: Lowerer<form::InToday>,
    code: lc::Code,
    text: derust_body::token::Text,
}
/// By reason, how many bodies of the program went to today's reader, and how many did not: for `-Z core=tell`.
#[derive(Default)]
pub struct Tally(std::sync::Mutex<std::collections::BTreeMap<String, u32>>);
impl Tally {
    fn add(&self, by: &ReadBy) {
        let name = match by {
            ReadBy::Today => return,
            ReadBy::Core => "taken".into(),
            ReadBy::Instead(NotTaken::Refused(why, detail)) if !detail.is_empty() => format!("{why:?} {detail}"),
            ReadBy::Instead(NotTaken::Refused(why, _)) => format!("{why:?}"),
            ReadBy::Instead(NotTaken::Lacks(what)) => format!("{what:?}"),
            ReadBy::Instead(NotTaken::NotShown(why)) => format!("{why:?}"),
            ReadBy::Instead(NotTaken::Wrong(_)) => "Wrong".into(),
            ReadBy::Instead(why) => format!("{why:?}"),
        };
        *self.0.lock().unwrap().entry(name).or_default() += 1;
    }
    /// A line for each.
    pub fn told(&self) -> String {
        let all = self.0.lock().unwrap();
        all.iter().map(|(name, count)| format!("core: {count} {name}\n")).collect()
    }
}

impl<'g> Fx<'g> {
    /// May the new way have the body that is about to be read?
    pub(super) fn begin_core(&mut self, f: FnId, form: reading::BodyForm) {
        let g = self.g;
        let is_ours = (f >= g.base.fns || g.old.making) && g.fns[f].has_body() && !g.fns[f].derived();
        self.asks_core = form == reading::BodyForm::Checked && is_ours && g.has_door();
        self.read_by = ReadBy::Today;
    }
    pub(super) fn end_core(&mut self, _f: FnId) {
        if self.asks_core && self.g.core_tells == crate::opts::CoreTells::Counts {
            self.g.core_tally.add(&self.read_by);
            if let (true, ReadBy::Instead(why)) = (self.g.old.making, &self.read_by) {
                let why = format!("{why:?}");
                eprintln!("core: std {} {}", why.replace(' ', ""), format!("{}::{}", self.g.module_path(self.g.fns[_f].module), self.g.name(self.g.fns[_f].name)));
            }
        }
        self.asks_core = false;
    }
    /// The body of `f` by the new way, if it can. All that stands before it is done: `Fx::b` knows its result and its
    /// checks.
    pub(super) fn by_core(&mut self, f: FnId) -> Result<(), NotTaken> {
        let g = self.g;
        let fun = &g.fns[f];
        let body = g.can_enter(f).map_err(NotTaken::NotShown)?;
        if fun.cabi || fun.vari {
            return Err(NotTaken::ForeignFn);
        }
        if g.pw != 8 {
            return Err(NotTaken::SmallAddresses);
        }
        let is_unknown = |name: &&'static str| !g.old.making && g.feature(name);
        if let Some(feature) = UNKNOWN_FEATURES.into_iter().find(is_unknown) {
            return Err(NotTaken::Feature(feature));
        }
        // An error in a declaration that the body names leaves by a panic. Then this one is not used again.
        let mut core = self.core.take().unwrap_or_else(|| {
            let mut reader = derust_body::Worker::new(g);
            reader.note_nothing();
            reader.tell(derust_body::told::Tells::Scopes);
            Box::new(Core {
                reader,
                lowerer: Lowerer::default(),
                code: Default::default(),
                text: Default::default(),
            })
        });
        let open = fun.body();
        let params = Door::body(g, body).params.iter().map(|param| param.pattern.clone());
        unfold::Unfolder::unfold(g, &mut self.x, f, open..g.behind_tree(open), params, &mut core.text)?;
        let checked = core.reader.check_text(body, &mut core.text);
        let later = checked.later.to_vec();
        let read = match checked.verdict {
            lc::Verdict::Code(_) => Ok(()),
            lc::Verdict::Missing(what, _) => Err(NotTaken::Lacks(what)),
            lc::Verdict::Wrong(errors) => Err(NotTaken::Wrong(errors[0])),
        };
        let done = read.and_then(|()| {
            core.code = core.reader.take_code(std::mem::take(&mut core.code));
            if !derust_borrows::check_at(g, &core.code, |n| core.reader.place(n)).is_empty() {
                return Err(NotTaken::Borrows);
            }
            // That std's may do what they do has been checked by rustc.
            let checks_const = self.kctx && !g.in_lib(g.fns[f].module);
            if checks_const && !g.calls_only_const(&core.code) {
                return Err(NotTaken::MoreThanConst);
            }
            // Today's reader turns this on when it comes upon such a value.
            self.drops_on();
            let before = (self.opqs, self.gener);
            let mut own;
            let lowerer = if fun.np == 0 {
                &mut core.lowerer
            } else {
                own = Lowerer::default();
                &mut own
            };
            let reader = &core.reader;
            for at in core.code.fns.iter_mut().flat_map(|f| &mut f.at) {
                *at = reader.place(*at);
            }
            let done = self
                .lower(lowerer, &core.code, Door::body(g, body))
                .and_then(|()| self.ask_later(&later))
                .map_err(|(why, detail)| NotTaken::Refused(why, detail));
            let done = done.and_then(|()| {
                let drops = checks_const && self.b.insts.iter().any(|inst| inst.op() == op::DROP);
                if drops { Err(NotTaken::MoreThanConst) } else { Ok(()) }
            });
            if done.is_err() {
                (self.opqs, self.gener) = before;
                self.pclos.clear();
                self.iconsts.clear();
            }
            done
        });
        self.core = Some(core);
        done
    }
    /// Notes for `G::leaked` what shows when all opaque types are known.
    fn ask_later(&mut self, questions: &[lc::AskLater]) -> Result<(), (Refused, String)> {
        if questions.is_empty() {
            return Ok(());
        }
        let g = self.g;
        let mut types = crate::door::types::Types::new(g);
        let mut leaks = vec![];
        for question in questions {
            let of = TraitId::at(question.of.0);
            let ty = types
                .of(question.ty, &mut |ty| self.with_items(ty))
                .map_err(|why| (Refused::Type, format!("{why:?}")))?;
            let bounds = self.env.iter().map(|b| Bound { tr: b.tr, args: self.norm(b.args, false) });
            let bounds = bounds.filter(|b| !b.args.is_local()).collect();
            leaks.push((question.at, of.into(), ty, bounds));
        }
        g.leaks.lock().unwrap().extend(leaks);
        Ok(())
    }
    /// Writes the instructions of `code` into `b`, and those of its closures into theirs.
    fn lower(
        &mut self,
        lowerer: &mut Lowerer<form::InToday>,
        code: &lc::Code,
        body: &derust_body::items::Body,
    ) -> Result<(), (Refused, String)> {
        let overflow = if self.leaves_overflow_open() {
            Overflow::ByInstance
        } else if self.nochk() {
            Overflow::Wraps
        } else {
            Overflow::Checked
        };
        let (params, ret) = (&*body.generics.kinds, body.ret.erased);
        let wanted = Wanted {
            code,
            params,
            ret,
            unwinds: self.unw,
            overflow,
            checks_pointers: self.ub,
            names_constants: self.g.strict.peek(),
            notes_lines: self.g.lines,
        };
        let types = crate::door::types::Types::new(self.g);
        let mut asked = Asked {
            fx: self,
            types,
            by_number: vec![],
            captures: HashMap::new(),
            detail: String::new(),
        };
        let done = lowerer
            .lower(&mut asked, wanted)
            .map_err(|why| (why, std::mem::take(&mut asked.detail)))?;
        // Of its closures, too, if something in it hangs on flags of the program.
        let (g, lib) = (self.g, self.b.lib);
        for (closure, written) in self.pclos.iter_mut().zip(&mut done.bodies[1..]) {
            closure.body.clear();
            closure.body.lib = lib;
            form::taken(g, &mut closure.body, written);
        }
        form::taken(g, &mut self.b, &mut done.bodies[0]);
        // Its drops are decided.
        (self.dr, self.dead) = (false, true);
        if self.names_opaque_types() {
            // What it is, is known when the fn that defines it is read: until then this body is like a generic one.
            (self.opqs, self.gener) = (true, true);
        }
        Ok(())
    }
    /// `ty` with what its associated types are, but for those of opaque types: see `Refused::KnownLate`.
    fn with_items(&mut self, ty: Ty) -> Ty {
        if self.g.names_opaque_type(ty) {
            ty
        } else {
            self.nz(ty)
        }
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
    /// An error that only the new reader has found: it stands, in plain words.
    pub(super) fn only_core_refuses(&self) {
        if let ReadBy::Instead(NotTaken::Wrong(error)) = &self.read_by {
            fail(error.at, format!("this is no valid Rust: {:?}", error.wrong))
        }
    }
}

impl G {
    /// Are all fns that a body calls `const`, whatever types it is made for?
    fn calls_only_const(&self, code: &lc::Code) -> bool {
        let is_const = |callee: &lc::Callee| match *callee {
            lc::Callee::Fn { id, .. } => match self.fn_row(id) {
                FnRow::Constructor(..) => true,
                FnRow::Fn(f) => {
                    let fun = &self.fns[f];
                    let is_new = f < self.base.fns && fun.inl & crate::collect::NEWFN != 0;
                    fun.konst && fun.home.is_own() && !is_new
                }
            },
            lc::Callee::Value | lc::Callee::Closure { .. } => false,
        };
        let formats = |inst: &lc::Inst| inst.op == lc::Op::Format && inst.n > 0;
        let may_be_exposed = self.feat(Feature::ConstTraitImpl) || self.feat(Feature::StagedApi);
        !may_be_exposed
            && code.callees.iter().all(is_const)
            && !code.fns.iter().flat_map(|f| &f.insts).any(formats)
    }
}

/// The compiler as `core/lower` sees it while it writes one body.
struct Asked<'a, 'g> {
    fx: &'a mut Fx<'g>,
    types: crate::door::types::Types<'g>,
    /// The types of the closures; first `()`, for the body itself.
    by_number: Vec<Ty>,
    /// By closure, those of what it holds.
    captures: HashMap<Ty, Vec<Ty>>,
    /// Which fn or type `Refused` is about.
    detail: String,
}
impl Asked<'_, '_> {
    fn type_of(&mut self, term: Term) -> Asks<Ty> {
        let fx = &mut *self.fx;
        let ty = self.types.of(term, &mut |ty| fx.with_items(ty)).map_err(|why| {
            self.detail = format!("{why:?}");
            Refused::Type
        })?;
        if self.fx.g.is_known_late(ty) {
            return Err(Refused::KnownLate);
        }
        Ok(ty)
    }
}
fn out(ty: Ty) -> li::Ty {
    li::Ty(ty.bits())
}
fn back(ty: li::Ty) -> Ty {
    Ty::of_bits(ty.0)
}
