//! The second go over a crate in whose declarations an error is certain, to find the others.
//!
//! A correct crate is read as if every declaration were right, and the first error ends that: what comes later relies
//! on what came before. Only then the crate is read once more, *leniently*: each declaration by itself, whose error is
//! kept while the others go on. The type or bound that was wrong is replaced in the tokens by one that nothing is known
//! of (`odd::wrong`), and the declaration is read again.
//!  The type of such a part is a struct with a name that no program can write. It is the same as no other type and has
//! no trait, so rules fail for it; but an error that names it is never told, and neither is one that follows from a
//! declaration that is lost altogether (`G::is_consequence`). In doubt nothing is said: a false error is worse than one
//! that is found only when the others are mended.
//!
//! This go never writes anything. If it does not find the error of the first go, that is told all the same.
use crate::around::opener;
use crate::fail::unless_wrong;
use crate::fx::Fx;
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, odd, s, tok};
use crate::mac::syntax::{broken, ends_reading, is_in_fn, Broken};
use crate::recover::words;
use crate::report::{in_other_words, line_of, syntax_instead, told_as, Told};
use crate::spans::path_start;
use crate::util::Phase;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

/// The name of the type that stands for a wrong one. No error that names it is told.
pub const WRONG: &str = "__type_error__";

thread_local!(
    /// The error that ended the first go of the crate that this thread compiles.
    static FIRST: std::cell::RefCell<Option<Told>> = const { std::cell::RefCell::new(None) }
);

/// What this go knows beside the tables of the crate.
#[derive(Default)]
pub struct Lenient {
    /// See importable.rs: each go has numbers of its own for what there is.
    pub importable: std::sync::OnceLock<Vec<Vec<crate::importable::Place>>>,
    pub showing: std::sync::OnceLock<crate::importable::Showing>,
    /// The tokens that were in the place of replaced ones.
    gone: Mutex<std::collections::HashMap<u32, u32>>,
    /// See similar.rs.
    pub names_of_modules: std::sync::OnceLock<crate::similar::Names>,
    /// See typenames.rs.
    pub ambiguous: std::sync::OnceLock<crate::typenames::Ambiguous>,
    /// By the `(` of each call in the bodies that are read again because of an error: what it calls, see around.rs.
    pub called: Mutex<std::collections::HashMap<u32, crate::around::Called>>,
    /// See alike.rs.
    pub members: std::sync::OnceLock<crate::fx::alike::Members>,
    pub other_names: std::sync::OnceLock<crate::fx::alike::OtherNames>,
    /// Is this such a go at all?
    pub on: bool,
    /// The type that stands for wrong ones, which only such a go has: to any other it would hide an error.
    wrong: Phase<Ty>,
    errors: Mutex<Vec<CompileError>>,
    /// The tokens at which these are, before `blame`: of one place the first error is told.
    places: Mutex<HashSet<u32>>,
    /// Names, as tokens, of declarations that are not there because they are wrong.
    lost: Mutex<HashSet<u32>>,
    /// Any other name may be such a one too.
    names: AtomicBool,
    /// A `derive` is wrong: it may be the one that knows an attribute.
    derives: AtomicBool,
    /// Traits of which an impl cannot be.
    incoherent: Mutex<HashSet<TraitId>>,
    /// What has been said of errors that only follow from others.
    left_out: Mutex<HashSet<String>>,
    /// Of each impl that is lost its trait and the names in its type: who has the trait is not known.
    unsure: Mutex<Vec<(u32, Vec<u32>)>>,
    /// The impls among them.
    impls: Mutex<HashSet<usize>>,
    /// Declarations from which a bound is gone, from where to where: what a parameter there can do is not known.
    vague: Mutex<Vec<(u32, u32)>>,
    not_rust: Mutex<Vec<Broken>>,
    /// See `mend_blocks`.
    broken: std::sync::OnceLock<Vec<Stretch>>,
    /// Where errors of syntax are that end no more than a block.
    of_blocks: std::sync::OnceLock<Vec<String>>,
}

/// Tokens that are put away.
#[derive(Clone, Copy)]
pub struct Stretch {
    pub from: u32,
    pub to: u32,
}

/// A declaration of which one part is wrong is checked again without that part, from the start, so that the others find
/// the state they expect.
#[derive(Default)]
pub struct Parts {
    /// How many have begun, and the one that is being checked, or 0.
    begun: u32,
    at: u32,
    /// Those that are left out.
    wrong: Vec<u32>,
}

/// How often one declaration is read at most. Its errors behind that many are not looked for.
const MOST_ROUNDS: u32 = 1000;

/// How often a declaration has been read. Each round has to mend something, or there would be no end.
#[derive(Default)]
struct Rounds {
    count: u32,
    /// Errors in expansions: the call in the source, where the macro has the token, and the text. A macro that stands
    /// for a type is expanded by each round, to other places, so that nothing is mended by what is replaced there.
    of_macros: Vec<(u32, u32, String)>,
}

impl Rounds {
    /// One has ended with an error. May there be another?
    #[cold]
    fn goes_on(&mut self) -> bool {
        self.count += 1;
        if self.count == MOST_ROUNDS {
            eprintln!("note: errors behind the {MOST_ROUNDS}th of a declaration are not looked for\n");
        }
        self.count < MOST_ROUNDS
    }
    /// Has an error like `e` been in an expansion before?
    #[cold]
    fn is_repeated(&mut self, g: &G, e: &CompileError) -> bool {
        if e.tok < crate::X0 || e.tok == NONE {
            return false;
        }
        let this = (g.srcpos(e.tok), g.written(e.tok), e.msg.clone());
        let known = self.of_macros.contains(&this);
        if !known {
            self.of_macros.push(this);
        }
        known
    }
}

/// Errors that say of an impl that it cannot be.
const OF_HEADS: [&str; 11] =
    ["E0117", "E0119", "E0120", "E0184", "E0199", "E0200", "E0204", "E0206", "E0210", "E0322", "E0751"];

/// Does `e` say that a name is not found, or means something else than what is needed?
pub fn is_of_name(e: &CompileError) -> bool {
    let codes = [
        "E0405", "E0411", "E0412", "E0422", "E0423", "E0424", "E0425", "E0432", "E0433", "E0531", "E0532", "E0573",
        "E0574", "E0576",
    ];
    codes.iter().any(|code| e.has_code(code))
}

impl Lenient {
    pub fn new(on: bool) -> Lenient {
        Lenient { on, ..Default::default() }
    }
}

/// May the crate be read again after `e`, which ended the first go? An error of syntax outside of a fn is told alone:
/// rustc reads no further either.
#[cold]
pub fn worthwhile(g: &G, e: &CompileError) -> bool {
    may_go_on(g, e, ends_reading(e))
}

/// `is_syntax`: if the text around `e` is no Rust, that is what is wrong.
fn may_go_on(g: &G, e: &CompileError, is_syntax: bool) -> bool {
    if g.lenient.on || g.given.is_some() || e.is_internal() {
        return false;
    }
    // What a macro has made may be no Rust where the text of the program is. Of that itself `first` does not know all.
    let of_text = || e.tok < crate::X0 && ends_reading(e) || crate::mac::syntax::first(g).is_some();
    let in_words = || (is_syntax && of_text()).then(|| in_other_words(g, e).unwrap_or_else(|| e.clone()));
    let syntax = syntax_instead(g, e).or_else(in_words);
    if let Some(syntax) = &syntax {
        let line = line_of(g, syntax);
        let all = broken(g).unwrap_or_default();
        let ends_block = all.iter().any(|broken| line_of(g, &broken.error) == line);
        if !ends_block || !all.iter().all(|broken| is_in_fn(g, broken)) {
            return false;
        }
    }
    let first = told_as(g, syntax.as_ref().unwrap_or(e));
    crate::crash::tell_instead(crate::opts::only_error(
        first.code.as_deref(),
        &first.msg,
        &first.below(),
        &first.parts,
    ));
    FIRST.set(Some(first));
    true
}

/// The same after the errors `errs` in bodies: only for an error of syntax, as all others are told with these.
#[cold]
pub fn worthwhile_for_syntax(g: &G, errs: &[CompileError]) -> bool {
    let Some(syntax) = crate::mac::syntax::first(g).filter(ends_reading) else {
        return false;
    };
    let line = line_of(g, &syntax);
    let is_the_same = |e: &&CompileError| e.code().is_none() && line_of(g, e) == line;
    errs.iter()
        .find(is_the_same)
        .or(errs.first())
        .is_some_and(|e| may_go_on(g, e, true))
}

/// The error that ended the first go.
#[cold]
pub fn take_first() -> Option<Told> {
    FIRST.take()
}

impl Fx<'_> {
    /// `f`, for one of many declarations. In a lenient go its error is kept, and the caller goes on without a result.
    #[inline(always)]
    pub fn alone<R>(&mut self, mut f: impl FnMut(&mut Self) -> R) -> Option<R> {
        if self.g.lenient.on {
            return self.kept(false, &mut f);
        }
        Some(f(self))
    }
    /// The same for `f` that reads types and bounds: those that are wrong are replaced, so it is called again.
    #[inline(always)]
    pub fn reading<R>(&mut self, mut f: impl FnMut(&mut Self) -> R) -> Option<R> {
        if self.g.lenient.on {
            return self.kept(true, &mut f);
        }
        Some(f(self))
    }
    /// `f` checks one part of the declaration for which `alone` was called; no other one depends on it.
    #[inline(always)]
    pub fn piece(&mut self, f: impl FnOnce(&mut Self)) {
        if self.parts.is_none() || self.begins_part() {
            f(self);
        }
        if let Some(parts) = &mut self.parts {
            parts.at = 0;
        }
    }
    /// The same for a part whose errors are raised at token `from`, or the one before it, though it is at `to()`. Only
    /// a lenient go asks for the place: the error that ended the first go is found there again.
    #[inline(always)]
    pub fn piece_at(&mut self, from: u32, to: impl FnOnce() -> u32, f: impl FnOnce(&mut Self)) {
        if self.parts.is_some() {
            return crate::fail::moved(from, to, || self.piece(f));
        }
        f(self);
    }
    /// Is the next part one to check?
    #[cold]
    fn begins_part(&mut self) -> bool {
        let parts = self.parts.as_mut().unwrap();
        parts.begun += 1;
        parts.at = parts.begun;
        !parts.wrong.contains(&parts.at)
    }
    /// What `f` finds for a message, unless there is an error in what it reads. An `Fx` that stopped in the middle
    /// still knows something of that, and one of `with_kept` goes to the next who asks: so it begins anew.
    #[cold]
    pub fn unless_wrong<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let found = unless_wrong(|| f(self));
        if found.is_none() {
            self.anew();
        }
        found
    }
    #[cold]
    #[inline(never)]
    fn kept<R>(&mut self, replace: bool, f: &mut dyn FnMut(&mut Self) -> R) -> Option<R> {
        let around = self.parts.replace(Box::default());
        let r = self.kept_in_parts(replace, f);
        self.parts = around;
        r
    }
    fn kept_in_parts<R>(&mut self, replace: bool, f: &mut dyn FnMut(&mut Self) -> R) -> Option<R> {
        let mut rounds = Rounds::default();
        loop {
            match guard(|| f(self)) {
                Ok(r) => return Some(r),
                Err(e) => {
                    let (puts_off, deferred) = (self.puts_off, self.deferred);
                    // The bounds of fns that were read before this one.
                    let (sigb, sigf) = (std::mem::take(&mut self.sigb), std::mem::take(&mut self.sigf));
                    let mut parts = self.parts.take().unwrap_or_default();
                    self.anew();
                    (self.puts_off, self.sigb, self.sigf) = (puts_off, sigb, sigf);
                    // It is read again later, when more is known.
                    if deferred {
                        self.deferred = true;
                        return None;
                    }
                    let replace = replace && !rounds.is_repeated(self.g, &e);
                    let goes_on = rounds.goes_on();
                    if !self.g.mended(e, replace) || !goes_on {
                        if parts.at == 0 || !goes_on {
                            return None;
                        }
                        parts.wrong.push(parts.at);
                    }
                    (parts.begun, parts.at) = (0, 0);
                    self.parts = Some(parts);
                }
            }
        }
    }
}

impl G {
    /// Makes the type that stands for wrong ones, before anything of the crate is there.
    #[cold]
    pub fn make_wrong_type(&self) {
        let id = AdtId::new(self.adts.len());
        let ty = self.new_ty(Tk::Struct(id), Nature::NONE);
        let name = self.new_text(WRONG.as_bytes());
        self.adts.push(Adt { ty, state: FieldsAre::Read, ..Adt::unit(name) });
        *self.lenient.wrong.get_mut() = ty;
    }
    pub fn wrong_type(&self) -> Ty {
        assert!(self.lenient.on, "a wrong type outside of a lenient go");
        *self.lenient.wrong
    }

    /// Keeps `e`. If it is of a declaration that is read, can that be read again without the wrong part?
    #[cold]
    fn mended(&self, e: CompileError, replace: bool) -> bool {
        /// Errors of paths and of types and traits by themselves, not of what an item has or lacks.
        const OF_TYPES: [&str; 26] = [
            "E0038", "E0106", "E0107", "E0121", "E0191", "E0212", "E0220", "E0221", "E0223", "E0224", "E0225", "E0229",
            "E0261", "E0277", "E0403", "E0404", "E0405", "E0411", "E0412", "E0423", "E0425", "E0433", "E0573", "E0603",
            "E0747", "E0782",
        ];
        let at = e.tok;
        // Another macro may have had its tokens at the same place before.
        let new = at >= crate::X0 || !self.lenient.places.lock().unwrap().contains(&at);
        let replace = replace && new && OF_TYPES.iter().any(|code| e.has_code(code));
        self.keep(e);
        self.unfinished();
        replace && self.replace(at)
    }
    /// What was being read when an error came is as before.
    #[cold]
    fn unfinished(&self) {
        for i in self.own_traits() {
            let x = self.traits.at(i);
            if x.state == BoundsAre::Reading {
                x.state = BoundsAre::Unread;
            }
        }
        for i in self.own_adts() {
            let x = self.adts.at(i);
            if x.state == FieldsAre::Reading {
                x.state = FieldsAre::Unread;
            }
        }
        for a in self.adts.slice(self.base.adts, self.own_adts().len()) {
            for i in a.variants..a.variants + a.nvariants {
                let x = self.variants.at(i as usize);
                if x.state == DiscIs::Evaluating {
                    (x.disc, x.state) = (0, DiscIs::Known);
                }
            }
        }
        for i in self.own_aliases() {
            let x = self.aliases.at(i);
            if x.state == AliasIs::Reading {
                x.state = AliasIs::Unread;
            }
        }
    }

    /// See `Fx::reading`.
    #[inline(always)]
    pub fn reading<R>(&self, mut f: impl FnMut() -> R) -> Option<R> {
        if !self.lenient.on {
            return Some(f());
        }
        let mut rounds = Rounds::default();
        loop {
            match guard(&mut f) {
                Ok(r) => return Some(r),
                Err(e) => {
                    let replace = !rounds.is_repeated(self, &e);
                    if !self.mended(e, replace) || !rounds.goes_on() {
                        return None;
                    }
                }
            }
        }
    }
    /// See `Fx::alone`.
    #[inline(always)]
    pub fn alone<R>(&self, f: impl FnOnce() -> R) -> Option<R> {
        if self.lenient.on {
            let kept = |e| {
                self.keep(e);
                self.unfinished();
            };
            return guard(f).map_err(kept).ok();
        }
        Some(f())
    }
    /// `e` is certain, but what comes behind does not depend on it: a lenient go goes on.
    #[cold]
    pub fn fault(&self, e: CompileError) {
        if !self.lenient.on {
            e.raise();
        }
        self.keep(e);
    }
    #[cold]
    pub fn keep(&self, mut e: CompileError) {
        if e.is_internal() {
            return crate::internal::remember(e.msg);
        }
        if self.is_consequence(&e) {
            return;
        }
        let raised_at = e.tok;
        self.blame(&mut e);
        let mut places = self.lenient.places.lock().unwrap();
        // What was raised at the same token can be blamed on several places.
        places.insert(raised_at);
        if e.tok != 0 && !places.insert(e.tok) && self.tells(&e) {
            return;
        }
        drop(places);
        self.lose_coherence(&e);
        self.lose_around(&e);
        self.lenient.errors.lock().unwrap().push(e);
    }
    /// Is `e` known already? The same is often found by several steps.
    fn tells(&self, e: &CompileError) -> bool {
        self.lenient
            .errors
            .lock()
            .unwrap()
            .iter()
            .any(|x| x.tok == e.tok && x.msg == e.msg)
    }
    /// A wrong auto trait or macro is not there for others.
    #[cold]
    fn lose_around(&self, e: &CompileError) {
        if e.has_code("E0567") || e.has_code("E0568") {
            let name = (1..e.tok).rev().find(|q| self.tok(*q) == kw(s::TRAIT)).map_or(0, |q| q + 1);
            self.lose(self.tok(name).payload());
        }
        // The trait is there for rustc, which goes on with it.
        if e.msg.starts_with("auto traits cannot ") {
            self.lose(self.tok(e.tok).payload());
        }
        // Which one of two with the same name is meant is not known.
        if e.has_code("E0201") {
            let name = words(&e.msg).first().and_then(|name| self.syms.find(name));
            name.into_iter().for_each(|name| self.lose(name));
        }
        if e.code().is_some() {
            return;
        }
        // `macro_rules! name {..}` around it.
        let is_macro = |q: u32| self.tok(q) == tok(k::MACID, s::MACRO_RULES) && self.tok(q + 1) == k::BANG;
        if let Some(q) = (1..e.tok).rev().find(|q| is_macro(*q)) {
            if q + 3 + self.tok(q + 3).payload() >= e.tok {
                self.lose(self.tok(q + 2).payload());
            }
        }
    }
    /// If `e` is one of those that say of an impl that it cannot be, no other impl of its trait is checked.
    #[cold]
    fn lose_coherence(&self, e: &CompileError) {
        if let Some(tr) = self.never_coherent(e) {
            self.lenient.incoherent.lock().unwrap().insert(tr);
        }
    }
    /// The trait of the impl that `e` is about, if it says that the impl cannot be.
    #[cold]
    pub fn never_coherent(&self, e: &CompileError) -> Option<TraitId> {
        OF_HEADS
            .iter()
            .any(|code| e.has_code(code))
            .then(|| self.trait_of_impl(e.tok))
            .flatten()
    }
    /// The trait of the impl around `q`.
    #[cold]
    pub fn trait_of_impl(&self, q: u32) -> Option<TraitId> {
        let own = self.timpls.slice(self.base.timpls, self.own_timpls().len());
        let around = |im: &&TImpl| {
            let (from, to) = self.declaration(im.tok);
            (from..to).contains(&q)
        };
        own.iter().find(around).map(|im| im.tr)
    }
    #[inline(always)]
    pub fn incoherent(&self, tr: TraitId) -> bool {
        self.lenient.on && self.lenient.incoherent.lock().unwrap().contains(&tr)
    }
    /// The errors that this go has kept, without those that rustc does not tell beside others of them.
    #[cold]
    pub fn take_kept(&self) -> Vec<CompileError> {
        let mut all = std::mem::take(&mut *self.lenient.errors.lock().unwrap());
        let in_same = |e: &CompileError, all: &[CompileError], other: &dyn Fn(&CompileError) -> bool| {
            let (from, to) = self.declaration(e.tok);
            all.iter().any(|x| x.tok != e.tok && (from..to).contains(&x.tok) && other(x))
        };
        // Whether a parameter is used is not asked of a type with another error in it, and an enum may have no
        // discriminants then.
        let no_value = |e: &CompileError| e.msg.starts_with("cycle detected when evaluating the discriminant");
        self.leave_out(&mut all, |e, all| (e.has_code("E0392") || no_value(e)) && in_same(e, all, &|x| !no_value(x)));
        // Is an impl nobody else could have, too, it does not matter with which other one it conflicts.
        let orphan = |e: &CompileError| e.has_code("E0117") || e.has_code("E0210");
        self.leave_out(&mut all, |e, all| e.has_code("E0119") && in_same(e, all, &orphan));
        // What an impl lacks is found out twice, the second time without what each type may leave out.
        let lacks = |e: &CompileError| e.has_code("E0046");
        self.leave_out(&mut all, |e, all| lacks(e) && self.is_behind(e, all, &lacks));
        // Nor is it told if the head of the impl is wrong.
        self.leave_out(&mut all, |e, all| lacks(e) && self.has_wrong_head(e.tok, all));
        // All `_` in the head of an item are one error.
        let unnamed = |e: &CompileError| e.has_code("E0121");
        self.leave_out(&mut all, |e, all| unnamed(e) && self.is_behind(e, all, &unnamed));
        self.leave_out_bounds(&mut all);
        // Several things to say of one place are nearly always one mistake.
        self.leave_out(&mut all, |e, all| {
            let before = all.iter().take_while(|x| !std::ptr::eq(*x, e));
            let other = |x: &CompileError| x.msg != e.msg && !(x.has_code("E0277") && e.has_code("E0277"));
            before.into_iter().any(|x| e.tok != 0 && x.tok == e.tok && other(x)) && !self.is_of_derive(e)
        });
        // `dyn Trait` without a trait, as that is wrong.
        self.leave_out(&mut all, |e, all| {
            e.has_code("E0224") && all.iter().any(|x| (e.tok + 1..e.tok + 3).contains(&x.tok))
        });
        let no_self = |e: &CompileError| e.has_code("E0307");
        self.leave_out(&mut all, |e, all| e.has_code("E0038") && in_same(e, all, &no_self));
        // Of an impl that cannot be nothing else is asked.
        let incoherent = self.lenient.incoherent.lock().unwrap();
        let own = self.timpls.slice(self.base.timpls, self.own_timpls().len());
        for im in own.iter().filter(|im| incoherent.contains(&im.tr)) {
            let (from, to) = self.declaration(im.tok);
            let of_head = |e: &CompileError| OF_HEADS.iter().any(|code| e.has_code(code));
            self.leave_out(&mut all, |e, _| !of_head(e) && (from..to).contains(&e.tok) && !self.is_of_derive(e));
        }
        crate::imports::told_together(self, &mut all);
        // All constants in a circle say so, and each step that comes to a bound without an end.
        let circle = |e: &CompileError| e.msg.contains("is a trivial const");
        self.leave_out(&mut all, |e, all| circle(e) && all.iter().find(|x| circle(x)).is_some_and(|x| x.tok != e.tok));
        let endless = |e: &CompileError| e.has_code("E0275");
        self.leave_out(&mut all, |e, all| endless(e) && in_same(e, all, &|x| endless(x) && x.tok > e.tok));
        all
    }
    /// Is there an error like `e` in the same declaration that was found before it?
    fn is_behind(&self, e: &CompileError, all: &[CompileError], like: &dyn Fn(&CompileError) -> bool) -> bool {
        let (from, to) = self.declaration(e.tok);
        let mut before = all.iter().take_while(|x| !std::ptr::eq(*x, e));
        before.any(|x| (from..to).contains(&x.tok) && like(x))
    }
    /// Is something wrong in the head of the impl around `q`, so that it is not known of what it is?
    fn has_wrong_head(&self, q: u32, all: &[CompileError]) -> bool {
        let codes = ["E0117", "E0119", "E0210", "E0391", "E0404", "E0405", "E0412", "E0425", "E0433", "E0726"];
        let (from, to) = self.declaration(q);
        let body = (from + 1..to).find(|q| self.tok(*q).kind() == k::LC).unwrap_or(to);
        let of_head = |x: &CompileError| (from..body).contains(&x.tok) && codes.iter().any(|code| x.has_code(code));
        all.iter().any(of_head)
    }
    /// Leaves out the bounds that are not met because of something else that is told, or are told already.
    /// Is it told of a field that what a `derive` makes calls something for? It does so for each field and each trait.
    fn is_of_derive(&self, e: &CompileError) -> bool {
        self.derive_asking(e).is_some()
    }
    /// The trait that `e` says a field lacks, and where the `derive` names it that asks for it.
    #[cold]
    pub fn derive_asking(&self, e: &CompileError) -> Option<(TraitId, u32)> {
        if e.tok >= crate::X0 {
            return None;
        }
        let asked = e.more.as_ref().and_then(|more| more.unmet.as_ref()).map(|unmet| unmet.asked);
        let compared = e.has_code("E0369").then(|| TraitId::at(self.lang[La::EQ as usize]));
        let tr = asked.or(compared)?;
        let place = unless_wrong(|| crate::requires::deriving(self, e.tok, tr)).flatten()?;
        Some((tr, place.tok))
    }
    fn leave_out_bounds(&self, all: &mut Vec<CompileError>) {
        let bound = |e: &CompileError| e.has_code("E0277");
        // Of the fields of a type, or the head of a fn, each condition is looked at once; an impl has several parts.
        let is_of = |e: &CompileError, word: u32| {
            let (from, to) = self.declaration(e.tok);
            let first = (from..to).find(|q| self.item_kw(*q));
            first.is_some_and(|q| self.tok(q) == kw(word))
        };
        let is_impl = |e: &CompileError| is_of(e, s::IMPL);
        // Each parameter needs a size.
        let is_parameter = |e: &CompileError| e.msg.starts_with("the size for values of type ") && is_of(e, s::FN);
        let is_derived = |e: &CompileError| self.is_of_derive(e);
        // For these it makes one call, or one check, for all fields.
        let is_once = |e: &CompileError| {
            let Some(tr) = e.more.as_ref().and_then(|more| Some(more.unmet.as_ref()?.asked)) else {
                return false;
            };
            let has_copy = || {
                unless_wrong(|| crate::requires::deriving(self, e.tok, COPY))
                    .flatten()
                    .is_some()
            };
            matches!(self.name(self.traits[tr].name), "Debug" | "Eq") || tr == CLONE && has_copy()
        };
        self.leave_out(all, |e, all| {
            bound(e)
                && !is_impl(e)
                && !is_parameter(e)
                && (!is_derived(e) || is_once(e))
                && self.is_behind(e, all, &|x| x.msg == e.msg && !is_impl(x) && is_derived(x) == is_derived(e))
        });
        let causes = ["E0072", "E0119", "E0184", "E0204", "E0275", "E0391"];
        self.leave_out(all, |e, all| {
            let (from, to) = self.declaration(e.tok);
            let cause = |x: &CompileError| causes.iter().any(|code| x.has_code(code));
            bound(e) && !is_derived(e) && all.iter().any(|x| (from..to).contains(&x.tok) && cause(x))
        });
        // The default of an associated type does not hold for the trait, and so for no impl.
        let own = self.timpls.slice(self.base.timpls, self.own_timpls().len());
        for im in own {
            if im.tr < self.base.traits {
                continue;
            }
            let of_trait = self.declaration(self.traits[im.tr].tok);
            let of_impl = self.declaration(im.tok);
            let within = |x: &CompileError, place: (u32, u32)| (place.0..place.1).contains(&x.tok) && bound(x);
            // `type Name: Bound = Type`
            let is_default = |x: &CompileError| {
                let start = (of_trait.0..x.tok)
                    .rev()
                    .find(|q| matches!(self.tok(*q).kind(), k::SEMI | k::LC | k::RC));
                start.is_some_and(|start| (start..x.tok + 1).any(|q| self.tok(q) == kw(s::TYPE)))
            };
            let of_default = |x: &CompileError| within(x, of_trait) && is_default(x);
            self.leave_out(all, |e, all| within(e, of_impl) && all.iter().any(of_default));
        }
    }
    /// Takes those out of `all` for which `doubtful` holds, which gets all of them, too.
    fn leave_out(&self, all: &mut Vec<CompileError>, doubtful: impl Fn(&CompileError, &[CompileError]) -> bool) {
        let doubts: Vec<bool> = all.iter().map(|e| doubtful(e, all)).collect();
        let mut doubts = doubts.into_iter();
        all.retain(|e| {
            let doubtful = doubts.next().unwrap();
            if doubtful {
                self.note_left_out(e);
            }
            !doubtful
        });
    }
    /// `e` follows from another error. If it is what ended the first go, it is not told either.
    fn note_left_out(&self, e: &CompileError) {
        self.lenient.left_out.lock().unwrap().insert(e.msg.clone());
    }
    pub fn was_left_out(&self, msg: &str) -> bool {
        self.lenient.left_out.lock().unwrap().contains(msg)
    }
    /// Is what the borrow checker says of the body of fn `f` in doubt, as its head is wrong?
    #[cold]
    pub fn doubts_loans(&self, f: FnId, e: &CompileError, kept: &[CompileError]) -> bool {
        let of_loans = [
            "E0381", "E0382", "E0499", "E0502", "E0503", "E0505", "E0506", "E0507", "E0515", "E0521", "E0594", "E0596",
            "E0597", "E0716",
        ];
        if !of_loans.iter().any(|code| e.has_code(code)) && !e.msg.starts_with("lifetime may not") {
            return false;
        }
        let (from, to) = self.declaration(self.fns[f].sig);
        kept.iter().any(|x| (from..to).contains(&x.tok))
    }

    /// The declaration with this name is not there because it is wrong.
    #[cold]
    pub fn lose(&self, name: u32) {
        if self.lenient.on {
            self.lenient.lost.lock().unwrap().insert(tok(k::IDENT, name));
        }
    }
    /// Any name may be missing that is not there: a glob import or a macro is wrong.
    #[cold]
    pub fn lose_names(&self) {
        self.lenient.names.store(true, Relaxed);
    }
    /// Impl `i` could not be read: nothing is known of its items, nor who has the trait.
    #[cold]
    pub fn lose_impl(&self, i: usize) {
        self.lenient.impls.lock().unwrap().insert(i);
        let im = &self.impls[i];
        if im.for_tok != 0 {
            let mut end = im.for_tok;
            while !matches!(self.tok(end).kind(), k::LC | k::SEMI | k::EOF) && self.tok(end) != kw(s::WHERE) {
                end += 1;
            }
            let names = |from: u32, to: u32| (from..to).map(|q| self.tok(q)).filter(|word| word.kind() == k::IDENT);
            // The trait is the last name in front of its arguments.
            let head = (im.ty_tok..im.for_tok).find(|q| self.tok(*q) == k::LT).unwrap_or(im.for_tok);
            let of = names(im.ty_tok, head).last().unwrap_or(0);
            self.lenient.unsure.lock().unwrap().push((of, names(im.for_tok, end).collect()));
        }
        for &(name, def, _) in self.items(im) {
            self.lose(name);
            if dk(def) == d::FN {
                self.lose_fn(FnId::of(def));
            }
        }
    }
    #[inline]
    pub fn lost_impl(&self, i: usize) -> bool {
        self.lenient.on && self.lenient.impls.lock().unwrap().contains(&i)
    }
    /// Trait `i` could not be read: it asks for nothing.
    #[cold]
    pub fn lose_trait(&self, i: TraitId) {
        let x = self.traits.at(i);
        (x.state, x.b0, x.ns, x.na, x.nb) = (BoundsAre::Read, 0, 0, 0, 0);
        self.lose(x.name);
    }
    /// Nothing is known of the associated types of `im`.
    #[cold]
    pub fn lose_types(&self, im: &Impl) {
        let ti = &self.timpls[im.id];
        for &(name, def, _) in self.items(im) {
            if dk(def) == d::ATYPE {
                let item = self.iitem(self.names.get(Owner::of_trait(ti.tr), name).ty, ti.tr);
                self.iitems.set((ti.items + item) as usize, ImplItem::of_ty(self.wrong_type()));
            }
        }
    }
    /// The fields of struct or enum `i` could not be read.
    #[cold]
    pub fn lose_adt(&self, i: AdtId) {
        let a = self.adts.at(i);
        (a.state, a.nf, a.nvariants) = (FieldsAre::Read, 0, 0);
        self.lose(a.name);
        self.lenient.vague.lock().unwrap().push(self.declaration(a.tok));
    }
    /// Const `i` has no value, and perhaps no type.
    #[cold]
    pub fn lose_const(&self, i: ConstId) {
        let c = self.consts.at(i);
        if c.ty == Ty::NONE {
            c.ty = self.wrong_type();
            self.lose(c.name);
        }
    }
    /// Alias `i` names no type.
    #[cold]
    pub fn lose_alias(&self, i: AliasId) {
        let x = self.aliases.at(i);
        (x.ty, x.state) = (self.wrong_type(), AliasIs::Read);
        if let Some(keyword) = (0..x.tok).rev().find(|q| self.tok(*q) == kw(s::TYPE)) {
            self.lose(self.tok(keyword + 1).payload());
        }
    }
    /// Nor can fn `f`: it has no parameters then, and its body is not looked at.
    #[cold]
    pub fn lose_fn(&self, f: FnId) {
        let x = self.fns.at(f);
        (x.params, x.ret, x.code) = (List::EMPTY, t::UNIT, FnCode::Lost.into());
        // It still has those of its impl.
        (x.np, x.nb, x.gt) = (x.nig, x.nib, 0);
        self.lose(x.name);
        self.lenient.vague.lock().unwrap().push(self.declaration(x.sig));
    }

    /// Puts the type or bound around token `at`, which is wrong, out of the way. False if that is none, or it is done.
    fn replace(&self, at: u32) -> bool {
        let place = if at < crate::X0 {
            self.type_around(at)
        } else {
            self.call_as_type(at)
        };
        let Some((from, to)) = place else {
            return false;
        };
        self.put_away(from, to);
        let (from, to) = self.declaration(from);
        if self.has_params(from, to) {
            self.lenient.vague.lock().unwrap().push((from, to));
        }
        true
    }
    /// Are there parameters in the declaration `from..to`, of which a bound may be missing now? Those of a trait or an
    /// impl may be around it.
    fn has_params(&self, mut from: u32, to: u32) -> bool {
        // Behind the `{` of a struct or enum: its head is in front of it.
        if self.tok(from).kind() == k::LC {
            from = self.declaration(from).0;
        }
        let items = [s::STRUCT, s::ENUM, s::FN, s::IMPL, s::TRAIT, s::TYPE].map(kw);
        let Some(q) = (from..to).find(|q| items.contains(&self.tok(*q))) else {
            return true;
        };
        if !items[..3].contains(&self.tok(q)) {
            return true;
        }
        let own = self.fns.slice(self.base.fns, self.own_fns().len());
        let around = own.iter().any(|f| f.nig != 0 && (q..to).contains(&f.sig));
        around || self.tok(q + 2) == k::LT || (q..to).any(|q| self.tok(q) == kw(s::IMPL))
    }
    /// The token at `q`, also if it is replaced now.
    #[cold]
    pub fn original(&self, q: u32) -> u32 {
        self.lenient.gone.lock().unwrap().get(&q).copied().unwrap_or(self.tok(q))
    }
    /// Finds what `mend_blocks` is to put away, as long as all the text is there.
    #[cold]
    pub fn find_broken_blocks(&self) {
        *self.lenient.not_rust.lock().unwrap() = broken(self).unwrap_or_default();
    }
    /// Is token `at` one that `mend_blocks` has put away?
    pub fn is_put_away(&self, at: u32) -> bool {
        let all = self.lenient.broken.get();
        all.is_some_and(|all| all.iter().any(|stretch| (stretch.from..stretch.to).contains(&at)))
    }
    /// Tells what is not Rust in the blocks of fns, and puts a value that fits everywhere in the place of the rest of
    /// each such block. Before any body is read, and behind all declarations.
    #[cold]
    pub fn mend_blocks(&self) {
        // The error that ended the first go may say the same in other words.
        let first =
            FIRST.with_borrow(|first| first.as_ref().map(|first| (first.line().to_string(), first.place.clone())));
        let mut stretches = vec![];
        let mut places: Vec<String> = vec![];
        let all: Vec<Broken> = self.lenient.not_rust.lock().unwrap().drain(..).collect();
        for Broken { error, from, to } in all.into_iter().filter(|broken| is_in_fn(self, broken)) {
            let told = told_as(self, &error);
            match first.as_ref().filter(|first| first.0 == told.line()) {
                Some(first) => places.push(first.1.clone()),
                None => {
                    places.push(told.place);
                    self.keep(error);
                }
            }
            self.put_tokens(from, to, |q| if q + 1 == to { odd::ANYTHING } else { k::SEMI });
            stretches.push(Stretch { from, to });
        }
        self.lenient.broken.get_or_init(|| stretches);
        self.lenient.of_blocks.get_or_init(|| places);
    }
    /// What is put away in the block at `open`.
    pub fn broken_in(&self, open: u32) -> impl Iterator<Item = Stretch> + '_ {
        let end = open + self.tok(open).payload();
        let all = self.lenient.broken.get().into_iter().flatten().copied();
        all.filter(move |stretch| (open..end).contains(&stretch.from))
    }
    /// Is `e` an error of syntax that ends no more than a block?
    pub fn ends_block(&self, e: &Told) -> bool {
        self.lenient.of_blocks.get().is_some_and(|places| places.contains(&e.place))
    }
    /// Replaces the tokens `from..to`.
    #[cold]
    pub fn put_away(&self, from: u32, to: u32) {
        self.put_tokens(from, to, |q| odd::wrong(to - q));
    }
    fn put_tokens(&self, from: u32, to: u32, token: impl Fn(u32) -> u32) {
        assert!(self.lenient.on, "a declaration is changed outside of a lenient go");
        let mut gone = self.lenient.gone.lock().unwrap();
        for q in from..to {
            // SAFETY: a lenient go reads declarations with one thread, and nobody holds a reference to a token.
            gone.entry(q).or_insert(self.tok(q));
            unsafe { *(self.toks as *mut u32).add(q as usize) = token(q) };
        }
    }
    /// What is in the brackets of the attribute behind `first` in which `at` is, from where to where.
    #[cold]
    pub fn attribute_around(&self, first: u32, at: u32) -> Option<(u32, u32)> {
        let is_start = |q: u32| {
            self.tok(q).kind() == k::LB
                && (self.tok(q - 1) == k::HASH || self.tok(q - 1) == k::BANG && self.tok(q - 2) == k::HASH)
        };
        // The error may be said of the `#`.
        let open = (at..at + 3)
            .find(|q| self.tok(at) == k::HASH && is_start(*q))
            .or_else(|| (first..=at).rev().find(|q| is_start(*q)))?;
        let end = open + self.tok(open).payload();
        if self.tok(open + 1) == tok(k::IDENT, s::DERIVE) {
            self.lenient.derives.store(true, Relaxed);
        }
        let whole = at <= end && end > open + 1 && odd::wrongs(self.tok(open + 1)) == 0;
        whole.then_some((open + 1, end))
    }
    /// `f()`, which reads the attributes at `first`. In a lenient go those that are wrong are put away.
    #[inline]
    pub fn with_attributes<R>(&self, first: u32, mut f: impl FnMut() -> R) -> R {
        if !self.lenient.on {
            return f();
        }
        loop {
            match guard(&mut f) {
                Ok(r) => return r,
                Err(e) => {
                    let Some((from, to)) = self.attribute_around(first, e.tok) else {
                        e.raise()
                    };
                    self.keep(e);
                    self.put_away(from, to);
                }
            }
        }
    }
    /// The item at `at` could not be read.
    #[cold]
    pub fn lose_item(&self, at: u32) {
        let mut q = at;
        while self.tok(q) == k::HASH {
            q += 2 + self.tok(q + 1).payload();
        }
        let named = [s::STRUCT, s::ENUM, s::TRAIT, s::TYPE, s::FN, s::CONST, s::STATIC, s::MOD].map(kw);
        let end = |word: u32| matches!(word.kind(), k::SEMI | k::LC | k::EQ | k::EOF);
        while !end(self.tok(q)) {
            if named.contains(&self.tok(q)) && self.tok(q + 1).kind() == k::IDENT {
                return self.lose(self.tok(q + 1).payload());
            }
            q += 1;
        }
        self.lose_names();
    }
    /// From where to where the call `name!(..)` reaches that stands for a type and has made the token `at`. That may be
    /// one of its arguments. Of calls in calls the outermost one.
    fn call_as_type(&self, at: u32) -> Option<(u32, u32)> {
        let written = if at == NONE { return None } else { self.srcpos(at) };
        if written == 0 || written >= crate::X0 {
            return None;
        }
        let mut found = None;
        // At the name of the macro, or within its brackets.
        let mut open = if self.tok(written).kind() == k::MACID {
            written + 2
        } else {
            opener(self, written)
        };
        while matches!(self.tok(open).kind(), k::LP | k::LB | k::LC) {
            if self.tok(open - 1) == k::BANG && self.tok(open - 2).kind() == k::MACID {
                let from = path_start(self, open - 2);
                // One behind these is an item.
                if matches!(self.tok(from - 1).kind(), k::SEMI | k::LC | k::RC | k::RB | k::EOF) {
                    break;
                }
                found = Some((from, open + self.tok(open).payload() + 1));
            }
            open = opener(self, open);
        }
        found
    }
    /// From where to where the type or bound reaches in which `at` is.
    fn type_around(&self, at: u32) -> Option<(u32, u32)> {
        if at == 0 || odd::wrongs(self.tok(at)) != 0 {
            return None;
        }
        let word = self.tok(at);
        if word == kw(s::UNDERSCORE) {
            return Some((at, at + 1));
        }
        if !matches!(word.kind(), k::IDENT | k::PATH)
            && ![s::SELFTY, s::SELF, s::SUPER, s::CRATE].map(kw).contains(&word)
        {
            return None;
        }
        let from = path_start(self, at);
        let mut to = from;
        loop {
            to += (self.tok(to) == k::PATH) as u32;
            match self.tok(to).kind() {
                // `Fn(A, B)`
                k::LP if self.tok(to - 1).kind() == k::IDENT => {
                    to += self.tok(to).payload() + 1;
                    return (self.tok(to) != k::ARROW).then_some((from, to));
                }
                k::IDENT | k::KW => to += 1,
                k::LT => {
                    let end = guard(|| self.skip_angles(to)).ok()?;
                    // The last `>` may be half of a `>>` that ends a type around this one.
                    let closed = |q: u32| self.tok(q) == k::GT || self.tok(q) == k::SHR;
                    if !closed(end - 1) || !self.balanced(to, end) {
                        return None;
                    }
                    to = end;
                }
                _ => return None,
            }
            if !matches!(self.tok(to).kind(), k::PATH | k::LT | k::LP) {
                return Some((from, to));
            }
        }
    }
    /// Are there as many `<` as `>` in `from..to`?
    fn balanced(&self, from: u32, to: u32) -> bool {
        let depth = |q: u32| match self.tok(q).kind() {
            k::LT => 1,
            k::SHL => 2,
            k::GT => -1,
            k::SHR => -2,
            _ => 0,
        };
        (from..to).map(depth).sum::<i32>() == 0
    }
    /// The names of the types and traits that the declaration around `q` is about, if it is one of a type or a trait or
    /// an impl.
    #[cold]
    pub fn heads_of(&self, q: u32) -> Vec<u32> {
        if q == 0 || q >= crate::X0 {
            return vec![];
        }
        let declares = [s::STRUCT, s::ENUM, s::TRAIT, s::IMPL].map(kw);
        let ends = |q: u32| matches!(self.tok(q).kind(), k::LC | k::SEMI | k::EOF);
        let mut head = self.declaration(q).0 + 1;
        while !ends(head) && !declares.contains(&self.tok(head)) {
            // Behind `pub(crate)`, attributes and what else stands in front.
            head += match self.tok(head).kind() {
                k::LP | k::LB => self.tok(head).payload() + 1,
                _ => 1,
            };
        }
        if ends(head) || self.tok(head - 1).kind() == k::COLON {
            return vec![];
        }
        if self.tok(head) != kw(s::IMPL) {
            return vec![self.tok(head + 1).payload()];
        }
        let from = if self.tok(head + 1) == k::LT {
            // Without its end the names are not known.
            match guard(|| self.skip_angles(head + 1)) {
                Ok(end) => end,
                Err(_) => return vec![],
            }
        } else {
            head + 1
        };
        let of_impl = (from..).take_while(|q| !ends(*q) && self.tok(*q) != kw(s::WHERE));
        of_impl
            .map(|q| self.tok(q))
            .filter(|word| word.kind() == k::IDENT)
            .map(|word| word.payload())
            .collect()
    }
    /// The declaration around `q`, with its body.
    pub fn declaration(&self, q: u32) -> (u32, u32) {
        let ends = |word: u32| matches!(word.kind(), k::SEMI | k::LC | k::RC | k::EOF);
        let from = (1..q).rev().find(|q| ends(self.tok(*q))).unwrap_or(0);
        let mut to = q;
        while !ends(self.tok(to)) {
            to += match self.tok(to).kind() {
                k::LP | k::LB => self.tok(to).payload() + 1,
                _ => 1,
            };
        }
        if self.tok(to).kind() == k::LC {
            to += self.tok(to).payload();
        }
        (from, to)
    }

    /// Does `e` only follow from another error, or may it?
    #[inline]
    pub fn is_consequence(&self, e: &CompileError) -> bool {
        let follows = self.lenient.on && self.may_follow(e);
        if follows {
            self.note_left_out(e);
        }
        follows
    }
    #[cold]
    fn may_follow(&self, e: &CompileError) -> bool {
        let label = e.more.as_ref().map_or("", |more| &more.label);
        if e.texts().any(|text| text.contains(WRONG)) || e.tok != 0 && odd::wrongs(self.tok(e.tok)) != 0 {
            return true;
        }
        if e.msg.starts_with("cannot find attribute") && self.lenient.derives.load(Relaxed) {
            return true;
        }
        if self.lenient.names.load(Relaxed) && is_of_name(e) {
            return true;
        }
        let lost = self.lenient.lost.lock().unwrap();
        let is_lost = |word: &str| self.syms.find(word).is_some_and(|sym| lost.contains(&tok(k::IDENT, sym)));
        if !lost.is_empty() && words(&e.msg).into_iter().chain(words(label)).any(is_lost) {
            return true;
        }
        drop(lost);
        let named = words(&e.msg);
        let says = |name: &u32| named.contains(&self.name(name.payload()));
        if self
            .lenient
            .unsure
            .lock()
            .unwrap()
            .iter()
            .any(|(of, types)| says(of) && types.iter().all(says))
        {
            return true;
        }
        // What names something lost is told only if that is a wrong name, too.
        if e.tok != 0 && !is_of_name(e) && self.names_lost(e.tok, self.path_end(e.tok)) {
            return true;
        }
        if e.msg.starts_with("at least one trait must be") {
            return true;
        }
        let of_traits = [
            "E0061", "E0117", "E0119", "E0207", "E0210", "E0220", "E0224", "E0271", "E0277", "E0282", "E0283", "E0284",
            "E0307", "E0308", "E0369", "E0392", "E0599", "E0600", "E0747",
        ];
        let vague = self.lenient.vague.lock().unwrap();
        vague.iter().any(|x| (x.0..x.1).contains(&e.tok)) && of_traits.iter().any(|code| e.has_code(code))
    }
    /// Behind the path at `q`, or `q + 1`.
    fn path_end(&self, mut q: u32) -> u32 {
        while self.tok(q + 1) == k::PATH && matches!(self.tok(q + 2).kind(), k::IDENT | k::KW) {
            q += 2;
        }
        q + 1
    }
    /// Is something lost that is named in `from..to`, or before that in the same statement?
    #[cold]
    pub fn names_lost(&self, mut from: u32, to: u32) -> bool {
        let lost = self.lenient.lost.lock().unwrap();
        if lost.is_empty() {
            return false;
        }
        while !matches!(self.tok(from - 1).kind(), k::SEMI | k::LC | k::RC) {
            from -= 1;
        }
        (from..to).any(|q| lost.contains(&self.tok(q)))
    }
}
