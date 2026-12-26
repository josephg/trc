//! The second go over a crate in whose declarations an error is certain, to find the others.
//!
//! A correct crate is read as if every declaration were right, and the first error ends that: what comes later relies
//! on what came before. Only then the crate is read once more, *leniently*: each declaration by itself, whose error is
//! kept while the others go on. The type or bound that was wrong is replaced in the tokens by one that nothing is known
//! of (`odd::wrong`), and the declaration is read again.
//!
//! The type of such a part is a struct with a name that no program can write. It is the same as no other type and has
//! no trait, so rules fail for it; but an error that names it is never told, and neither is one that follows from a
//! declaration that is lost altogether (`G::follows`). In doubt nothing is said: a false error is worse than one that
//! is found only when the others are mended.
//!
//! This go never writes anything. If it does not find the error of the first go, that is told all the same.
use crate::fx::Fx;
use crate::glob::*;
use crate::lex::{k, kw, odd, s, tok};
use crate::recover::words;
use crate::report::{goes_first_of_all, told_as, Told};
use crate::spans::path_start;
use std::collections::HashSet;
use std::sync::Mutex;

/// The name of the type that stands for a wrong one, as rustc writes it.
const WRONG: &str = "{type error}";

/// The error that ended the first go.
static FIRST: Mutex<Option<Told>> = Mutex::new(None);

/// What this go knows beside the tables of the crate.
#[derive(Default)]
pub struct Lenient {
    /// Is this such a go at all?
    pub on: bool,
    /// The type that stands for wrong ones.
    wrong: Phase<Ty>,
    errors: Mutex<Vec<CompileError>>,
    /// Names, as tokens, of declarations that are not there because they are wrong.
    lost: Mutex<HashSet<u32>>,
    /// The impls among them.
    impls: Mutex<HashSet<usize>>,
    /// Declarations from which a bound is gone, from where to where: what a parameter there can do is not known.
    vague: Mutex<Vec<(u32, u32)>>,
}

impl Lenient {
    pub fn new(on: bool) -> Lenient {
        Lenient { on, ..Default::default() }
    }
}

/// May the crate be read again after `e`, which ended the first go? An error of syntax is told alone: what it leaves
/// of the text is not what was meant.
#[cold]
pub fn worthwhile(g: &G, e: &CompileError) -> bool {
    if g.lenient.on || g.given.is_some() || goes_first_of_all(g, e) {
        return false;
    }
    let syntax = e.code().is_none() && (e.msg.starts_with("expected ") || e.msg.starts_with("unexpected "));
    if syntax || e.msg.starts_with("internal compiler error") {
        return false;
    }
    *FIRST.lock().unwrap() = Some(told_as(g, e));
    true
}

/// The error that ended the first go.
#[cold]
pub fn take_first() -> Option<Told> {
    FIRST.lock().unwrap().take()
}

impl Fx<'_> {
    /// `f`, for one of many declarations. In a lenient go its error is kept, and the caller goes on without a result.
    #[inline]
    pub fn alone<R>(&mut self, mut f: impl FnMut(&mut Self) -> R) -> Option<R> {
        if self.g.lenient.on {
            return self.kept(false, &mut f);
        }
        Some(f(self))
    }
    /// The same for `f` that reads types and bounds: those that are wrong are replaced, so it is called again.
    #[inline]
    pub fn reading<R>(&mut self, mut f: impl FnMut(&mut Self) -> R) -> Option<R> {
        if self.g.lenient.on {
            return self.kept(true, &mut f);
        }
        Some(f(self))
    }
    #[cold]
    #[inline(never)]
    fn kept<R>(&mut self, replace: bool, f: &mut dyn FnMut(&mut Self) -> R) -> Option<R> {
        loop {
            match guard(|| f(self)) {
                Ok(r) => return Some(r),
                Err(e) => {
                    self.anew();
                    let at = e.tok;
                    self.g.keep(e);
                    if !replace || !self.g.replace(at) {
                        return None;
                    }
                }
            }
        }
    }
}

impl G {
    /// Makes the type that stands for wrong ones, before anything of the crate is there.
    #[cold]
    pub fn make_wrong_type(&self) {
        let id = self.adts.len() as u32;
        let ty = self.new_ty(Tk::Struct(id), 0);
        let name = self.new_text(WRONG.as_bytes());
        self.adts.push(Adt { ty, state: 2, ..Adt::unit(name) });
        *self.lenient.wrong.get_mut() = ty;
    }
    pub fn wrong_type(&self) -> Ty {
        *self.lenient.wrong
    }

    /// See `Fx::alone`.
    #[inline]
    pub fn alone<R>(&self, f: impl FnOnce() -> R) -> Option<R> {
        if self.lenient.on {
            return guard(f).map_err(|e| self.keep(e)).ok();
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
        if e.msg.starts_with("internal compiler error") || self.follows(&e) {
            return;
        }
        self.blame(&mut e);
        self.lenient.errors.lock().unwrap().push(e);
    }
    /// The errors that this go has kept.
    #[cold]
    pub fn take_kept(&self) -> Vec<CompileError> {
        let mut all = std::mem::take(&mut *self.lenient.errors.lock().unwrap());
        // Something may have been lost after an error about it was found.
        all.retain(|e| !self.follows(e));
        all
    }

    /// The declaration with this name is not there because it is wrong.
    #[cold]
    pub fn lose(&self, name: u32) {
        if self.lenient.on {
            self.lenient.lost.lock().unwrap().insert(tok(k::IDENT, name));
        }
    }
    /// Impl `i` could not be read: nothing is known of its items, nor who has the trait.
    #[cold]
    pub fn lose_impl(&self, i: usize) {
        self.lenient.impls.lock().unwrap().insert(i);
        let im = &self.impls[i];
        if im.for_tok != 0 {
            (im.ty_tok..im.for_tok)
                .filter(|q| self.tok(*q) & 63 == k::IDENT)
                .for_each(|q| self.lose(self.tok(q) >> 6));
        }
        for &(name, def, _) in self.items(im) {
            self.lose(name);
            if dk(def) == d::FN {
                self.lose_fn(di(def));
            }
        }
    }
    #[inline]
    pub fn lost_impl(&self, i: usize) -> bool {
        self.lenient.on && self.lenient.impls.lock().unwrap().contains(&i)
    }
    /// Nor can fn `f`: it has no parameters then, and its body is not looked at.
    #[cold]
    pub fn lose_fn(&self, f: usize) {
        let x = self.fns.at(f);
        (x.params, x.nparams, x.ret, x.body, x.np, x.nb) = (0, 0, t::UNIT, 0, 0, 0);
        self.lose(x.name);
    }

    /// Puts the type or bound around token `at`, which is wrong, out of the way. False if that is none, or it is done.
    fn replace(&self, at: u32) -> bool {
        let Some((from, to)) = self.type_around(at) else { return false };
        for q in from..to {
            // SAFETY: a lenient go reads declarations with one thread, and nobody holds a reference to a token.
            unsafe { *(self.toks as *mut u32).add(q as usize) = odd::wrong(to - q) };
        }
        self.lenient.vague.lock().unwrap().push(self.declaration(from));
        true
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
        if !matches!(word & 63, k::IDENT | k::PATH) && ![s::SELFTY, s::SELF, s::SUPER, s::CRATE].map(kw).contains(&word) {
            return None;
        }
        let from = path_start(self, at);
        let mut to = from;
        loop {
            to += (self.tok(to) == k::PATH) as u32;
            match self.tok(to) & 63 {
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
            if self.tok(to) != k::PATH && self.tok(to) != k::LT {
                return Some((from, to));
            }
        }
    }
    /// Are there as many `<` as `>` in `from..to`?
    fn balanced(&self, from: u32, to: u32) -> bool {
        let depth = |q: u32| match self.tok(q) & 63 {
            k::LT => 1,
            k::SHL => 2,
            k::GT => -1,
            k::SHR => -2,
            _ => 0,
        };
        (from..to).map(depth).sum::<i32>() == 0
    }
    /// The declaration around `q`, with its body.
    fn declaration(&self, q: u32) -> (u32, u32) {
        let ends = |word: u32| matches!(word & 63, k::SEMI | k::LC | k::RC | k::EOF | k::GAP);
        let from = (1..q).rev().find(|q| ends(self.tok(*q))).unwrap_or(0);
        let mut to = q;
        while !ends(self.tok(to)) {
            to += match self.tok(to) & 63 {
                k::LP | k::LB => (self.tok(to) >> 6) + 1,
                _ => 1,
            };
        }
        if self.tok(to) & 63 == k::LC {
            to += self.tok(to) >> 6;
        }
        (from, to)
    }

    /// Does `e` only follow from another error, or may it?
    #[cold]
    pub fn follows(&self, e: &CompileError) -> bool {
        if !self.lenient.on {
            return false;
        }
        let label = e.more.as_ref().map_or("", |more| &more.label);
        if e.msg.contains(WRONG) || label.contains(WRONG) || e.tok != 0 && odd::wrongs(self.tok(e.tok)) != 0 {
            return true;
        }
        let lost = self.lenient.lost.lock().unwrap();
        let is_lost = |word: &str| self.syms.find(word).is_some_and(|sym| lost.contains(&tok(k::IDENT, sym)));
        if !lost.is_empty() && words(&e.msg).into_iter().chain(words(label)).any(is_lost) {
            return true;
        }
        let of_traits = ["E0277", "E0282", "E0283", "E0284", "E0308", "E0369", "E0271", "E0599", "E0220"];
        let vague = self.lenient.vague.lock().unwrap();
        vague.iter().any(|x| (x.0..x.1).contains(&e.tok)) && of_traits.iter().any(|code| e.has_code(code))
    }
    /// Is something lost that is named in `from..to`?
    #[cold]
    pub fn names_lost(&self, from: u32, to: u32) -> bool {
        let lost = self.lenient.lost.lock().unwrap();
        !lost.is_empty() && (from..to).any(|q| lost.contains(&self.tok(q)))
    }
}
