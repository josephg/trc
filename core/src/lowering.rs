//! The way of a body: `core/body` reads and checks it through the door, `core/borrows` looks at its moves and borrows,
//! and `core/lower` writes its instructions. What can't be compiled yet has a name. In the program that is an error;
//! a fn of std gets a body that says so when it runs, as programs reach far more of std than they use.
use super::*;
use crate::door::FnRow;
use derust_body::code as lc;
use derust_body::door::Door;
use derust_body::problem::Missing;
use derust_body::token::{Literal, Symbol};
use derust_lower::ir as li;
use derust_lower::{
    CallBy as By, Callee, Class, Constants, Field, Form, FormatArg, Intrinsic, Known, Lowerer, Overflow, Passing,
    Refused, Routine, Row, Tags, Tail, Target, Tells, Variant, Wanted,
};
use derust_traits::items::ParamKind;
use derust_traits::{ids, term::Term};
use std::collections::HashMap;

#[path = "lowering/closures.rs"]
mod closures;
#[path = "lowering/form.rs"]
mod form;
#[path = "lowering/made.rs"]
mod made;
#[path = "lowering/target.rs"]
mod target;
#[path = "lowering/unfold.rs"]
mod unfold;
use unfold::{Of, Unfolder};

type Asks<X> = Result<X, Refused>;

/// Why a body is not compiled.
#[derive(Clone, PartialEq, Debug)]
pub enum NotTaken {
    /// The door can't show it.
    NotShown(crate::door::NotShown),
    /// The crate has no `core` with the items that the reader knows by their paths.
    NoCore,
    /// It calls into C, or C calls it.
    ForeignFn,
    /// A `const fn` that does more than call others and inherent methods that are `const`: drops something, calls a
    /// value or a trait's fn, formats. Whether it may, only today's reader knows.
    MoreThanConst,
    /// For wasm: the instructions come out with numbers of the wrong size.
    SmallAddresses,
    /// The program turns on an unstable feature that the new reader knows nothing of.
    Feature(&'static str),
    /// With its place.
    Lacks(Missing, u32),
    /// `core/lower` can't write it; if it has one, the name of the fn that it is about.
    Refused(Refused, String),
    /// `panic!` with a single value, as until 2018.
    OldPanic,
    /// It calls a `macro`, which sees names that the body doesn't.
    MacroOfModule,
    /// It has errors.
    Wrong(Vec<lc::Error>),
    /// What the borrow checker says, each with its token.
    Borrows(Vec<(u32, u16, String)>),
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
            NotTaken::Feature(name) => format!("the unstable feature `{name}`"),
            NotTaken::Wrong(errors) => {
                errors.first().map_or(String::new(), |error| format!("called wrong: {}", error.wrong.words()))
            }
            NotTaken::Borrows(faults) => faults.first().map_or(String::new(), |fault| format!("called wrong: {}", fault.2)),
            other => of(format!("{other:?}")),
        }
    }
}
/// Unstable features whose rules are only in today's reader.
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

/// What the new way keeps from one body to the next.
pub struct Core<'g> {
    reader: derust_body::Worker<'g, G>,
    /// What it knows of types stays from body to body. In a generic one that hangs on its bounds: whether there is
    /// something to drop, or what `T::Item` is. So such a body gets a new one.
    lowerer: Lowerer<form::InToday>,
    code: lc::Code,
    text: derust_body::token::Text,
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
        let done = self.by_core(f, None);
        if g.core_tells == crate::opts::CoreTells::Counts {
            g.core_tally.add(&done);
        }
        let Err(why) = done else { return };
        let at = g.fns[f].body();
        if g.in_lib(g.fns[f].module) {
            let path = format!("{}::{}", g.path_of(g.fns[f].module), g.name(g.fns[f].name));
            if g.core_tells == crate::opts::CoreTells::Counts {
                eprintln!("core: std {} {path}", why.words());
            }
            let says = format!("derust can't compile this yet: {}, in {path}", why.words());
            if self.by_core(f, Some(&says)).is_err() {
                // Not even its parameters or its result can be told.
                self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
                self.dead = true;
            }
            return;
        }
        self.refuse(at, why)
    }
    /// The body at `at` can't be compiled.
    fn refuse(&mut self, at: u32, why: NotTaken) -> ! {
        let mut errors = match &why {
            NotTaken::Wrong(errors) => {
                errors.iter().map(|error| said(error.at, error.wrong.words(), error.wrong.code())).collect()
            }
            NotTaken::Borrows(faults) => faults.iter().map(|(at, code, words)| said(*at, words, Some(*code))).collect(),
            _ => {
                let at = if let NotTaken::Lacks(_, at) = why { at } else { at };
                vec![CompileError::new(at, format!("derust can't compile this yet: {}", why.words()))]
            }
        };
        let first = errors.remove(0);
        self.others = errors;
        first.raise()
    }
    /// `says`: not its text, but one that only panics with this.
    fn by_core(&mut self, f: FnId, says: Option<&str>) -> Result<(), NotTaken> {
        let g = self.g;
        let fun = &g.fns[f];
        self.can_be_read()?;
        let body = g.can_enter(f).map_err(NotTaken::NotShown)?;
        if fun.cabi || fun.vari {
            return Err(NotTaken::ForeignFn);
        }
        let mut core = self.core();
        let open = fun.body();
        let whose = Of { body, module: fun.module, open: Some(open) };
        let params = Door::body(g, body).params.iter().map(|param| param.pattern.clone());
        let made = match says {
            Some(says) => Some(made::Made::panics(params.len(), says)),
            None => g.made_body(f),
        };
        match made {
            Some(made) => made.tokens(g, open, &mut core.text),
            None => Unfolder::unfold(g, &mut self.x, whose, open..g.behind_tree(open), params, &mut core.text)?,
        }
        self.written(core, body)
    }
    /// Writes the instructions of the constant expression with the text `of` into `Fx::b`, whose local 0 gets the value,
    /// of type `ty`. It belongs to the item that this has entered. The value, if it is a known number.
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
        let whose = Of { body, module: self.module, open: None };
        Unfolder::unfold(g, &mut self.x, whose, of, std::iter::empty(), &mut core.text)?;
        self.b.clear();
        self.written(core, body)
    }
    fn can_be_read(&self) -> Result<(), NotTaken> {
        let g = self.g;
        if !g.has_door() {
            return Err(NotTaken::NoCore);
        }
        if g.pw != 8 {
            return Err(NotTaken::SmallAddresses);
        }
        match UNKNOWN_FEATURES.into_iter().find(|name| g.feature(name)) {
            Some(feature) => Err(NotTaken::Feature(feature)),
            None => Ok(()),
        }
    }
    /// An error in a declaration that the body names leaves by a panic. Then this one is not used again.
    fn core(&mut self) -> Box<Core<'g>> {
        let g = self.g;
        self.core.take().unwrap_or_else(|| {
            let mut reader = derust_body::Worker::new(g);
            reader.note_nothing();
            reader.tell(derust_body::told::Tells::Scopes);
            Box::new(Core {
                reader,
                lowerer: Lowerer::default(),
                code: Default::default(),
                text: Default::default(),
            })
        })
    }
    /// Checks the text that `core` has for `body`, and writes its instructions.
    fn written(&mut self, mut core: Box<Core<'g>>, body: derust_body::items::BodyId) -> Result<(), NotTaken> {
        let done = self.checked(&mut core, body);
        self.core = Some(core);
        done
    }
    fn checked(&mut self, core: &mut Core<'g>, body: derust_body::items::BodyId) -> Result<(), NotTaken> {
        let g = self.g;
        let checked = core.reader.check_text(body, &mut core.text);
        let later = checked.later.to_vec();
        match checked.verdict {
            lc::Verdict::Code(_) => {}
            lc::Verdict::Missing(what, at) => return Err(NotTaken::Lacks(what, at)),
            lc::Verdict::Wrong(errors) => return Err(NotTaken::Wrong(errors.to_vec())),
        }
        core.code = core.reader.take_code(std::mem::take(&mut core.code));
        let faults = derust_borrows::check_at(g, &core.code, |n| core.reader.place(n));
        if !faults.is_empty() {
            let words = |fault| derust_borrows::words::words(g, &crate::door::survey::Called(g), &core.code, fault);
            let told = faults.iter().map(|fault| (fault.at, fault.what.code(), words(fault)));
            return Err(NotTaken::Borrows(told.collect()));
        }
        if self.kctx && !g.calls_only_const(&core.code) {
            return Err(NotTaken::MoreThanConst);
        }
        // Today's reader turns this on when it comes upon such a value.
        self.drops_on();
        let before = (self.opqs, self.gener);
        let row = Door::body(g, body);
        let mut own;
        let lowerer = if row.generics.kinds.is_empty() {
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
            .lower(lowerer, &core.code, row)
            .and_then(|()| self.ask_later(&later))
            .map_err(|(why, detail)| NotTaken::Refused(why, detail));
        let done = done.and_then(|()| {
            let drops = self.kctx && self.b.insts.iter().any(|inst| inst.op() == op::DROP);
            if drops { Err(NotTaken::MoreThanConst) } else { Ok(()) }
        });
        if done.is_err() {
            (self.opqs, self.gener) = before;
            self.pclos.clear();
            self.iconsts.clear();
        }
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
            is_initializer: body.owner == derust_body::items::Owner::Const,
            notes_lines: self.g.lines,
        };
        let types = crate::door::types::Types::new(self.g);
        let mut asked = Asked {
            np: params.len() as u32,
            fx: self,
            types,
            by_number: vec![],
            captures: HashMap::new(),
            detail: String::new(),
        };
        let done = lowerer
            .lower(&mut asked, wanted)
            .map_err(|why| (why, std::mem::take(&mut asked.detail)))?;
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
}

impl G {
    /// The value of a constant that is written as a number, with or without a `-`, or as `true`, a character ..
    fn number_there(&self, at: std::ops::Range<u32>, ty: Ty) -> Option<i64> {
        let is_negative = self.tok(at.start) == k::MINUS;
        let first = at.start + u32::from(is_negative);
        if first + 1 != at.end || !(is_int(ty) || ty == t::BOOL || ty == t::CHAR) || crate::fx::wide::is_wide(ty) {
            return None;
        }
        let token = self.tok(first);
        let bits = match token.kind() {
            k::KW if token == kw(s::TRUE) => 1,
            k::KW if token == kw(s::FALSE) => 0,
            k::INT | k::INTBIG | k::CHAR | k::BYTE => {
                match &*self.literal_for_body(crate::door::tokens::literal(token))? {
                    Literal::Int(value, _) => *value,
                    Literal::Char(c) => *c as u128,
                    Literal::Byte(byte) => (*byte).into(),
                    _ => return None,
                }
            }
            _ => return None,
        };
        let layout = self.layout(ty);
        let is_signed = is_signed(ty);
        let most = u128::MAX >> (128 - 8 * layout.size + u32::from(is_signed));
        // One that is too large is for the reader to tell.
        let fits = bits <= most + u128::from(is_signed && is_negative) && (is_signed || !is_negative);
        fits.then(|| if is_negative { (bits as i64).wrapping_neg() } else { bits as i64 })
    }
}
fn said(at: u32, words: &str, code: Option<u16>) -> CompileError {
    let error = CompileError::new(at, words);
    match code {
        Some(code) => error.with_code(code),
        None => error,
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
    /// How many parameters its item has.
    np: u32,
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
