//! Tells errors and warnings, and what is wrong with `main`.
use crate::{attr, drive::Stop, fx::Fx, glob::*, lex, mac, opts};
use std::sync::atomic::Ordering::*;
use std::sync::{Mutex, MutexGuard};

/// The errors of a crate that all threads have found so far. Each goes on after an error, with the next fn.
#[derive(Default)]
pub struct Errors(Mutex<Vec<CompileError>>);

impl Errors {
    pub fn none(&self) -> bool {
        self.list().is_empty()
    }
    pub fn list(&self) -> MutexGuard<'_, Vec<CompileError>> {
        self.0.lock().unwrap()
    }
    pub fn add(&self, g: &G, mut e: CompileError) {
        g.blame(&mut e);
        self.list().push(e);
    }
    /// The same for one that `fx` has found, whose state is not to be trusted then.
    pub fn add_and_reset(&self, fx: &mut Fx, e: CompileError) {
        self.add(fx.g, e);
        fx.anew();
    }
    /// Adds the error of `f`, if it has one.
    pub fn check(&self, g: &G, f: impl FnOnce()) {
        if let Err(e) = guard(f) {
            self.add(g, e);
        }
    }
    /// What `read` makes of the body of `f`, if there is no error in it.
    pub fn in_body<'g, R>(&self, fx: &mut Fx<'g>, f: u32, read: impl FnOnce(&mut Fx<'g>) -> R) -> Option<R> {
        match guard(|| read(fx)) {
            Ok(r) => Some(r),
            Err(mut e) => {
                if e.tok == 0 {
                    e.tok = fx.lost(f);
                }
                self.add_and_reset(fx, e);
                None
            }
        }
    }
    /// Tells them in the order of the source, each once, and forgets them.
    pub fn tell(&self, g: &G) -> Result<(), Stop> {
        let mut errs = std::mem::take(&mut *self.list());
        errs.sort_by_cached_key(|e| (g.order(e.tok), e.msg.clone()));
        errs.dedup_by(|a, b| a.tok == b.tok && a.msg == b.msg && a.at.is_none() && b.at.is_none());
        for e in errs.iter().take(MOST) {
            report(g, e);
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(Stop::Failed)
        }
    }
}

/// So many errors are told at most.
const MOST: usize = 200;

/// Tells the error of `r`, if it is one: then the compilation ends here.
pub fn told<T>(g: &G, r: Result<T, CompileError>) -> Result<T, Stop> {
    r.map_err(|e| {
        report(g, &e);
        Stop::Failed
    })
}

/// There is no `main`: is one declared in an `extern` block?
#[cold]
pub fn no_main(g: &G) -> &'static str {
    if !g.feat(mac::NOSTD) || g.feat(mac::WITHSTD) {
        return "undefined symbol: `main`";
    }
    if !g
        .exports
        .lock()
        .unwrap()
        .iter()
        .any(|e| e.1 == attr::HANDLER && e.0 >= g.base.fns)
    {
        return "`#[panic_handler]` function required, but not found";
    }
    if g.unwind {
        "unwinding panics are not supported without std"
    } else {
        "undefined symbol: `main`"
    }
}

#[cold]
pub fn foreign_main(g: &G) {
    for f in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[f];
        if f.name == lex::s::MAIN && f.body == 0 && f.tr == 0 && f.self_ty == NONE && g.own(f.sig) {
            fail(attr::head_of(g, f.sig - 1), "the `main` function cannot be declared in an `extern` block");
        }
    }
}

/// `e` is told at the last token of the first file, or its last character if it has none.
#[cold]
pub fn at_end_of_root(g: &G, e: &mut CompileError) {
    let Some(first) = g.cut(g.crates.last().map_or(0, |c| c.tok)) else {
        return;
    };
    let last = end_of_root(g);
    if last > first.base && g.tok(last) & 63 != lex::k::EOF {
        return;
    }
    let file = first.file;
    if let Some(i) = g.src[file.s..file.e].iter().rposition(|c| !c.is_ascii_whitespace()) {
        (e.tok, e.at) = (0, Some((file, file.s + i)));
    }
}

/// What is imported as `main`, else the last token of the root file.
#[cold]
pub fn end_of_root(g: &G) -> u32 {
    let named = (0..g.imports.len())
        .map(|i| &g.imports[i])
        .find(|i| i.module == *g.root && i.name == lex::s::MAIN);
    if let Some(i) = named {
        return i.tok;
    }
    let Some(first) = g.cut(g.crates.last().map_or(0, |c| c.tok)) else {
        return 0;
    };
    let last = g
        .files
        .cuts
        .iter()
        .filter(|c| c.n != 0 && std::ptr::eq(c.file, first.file))
        .last();
    last.map_or(0, |c| c.base + c.n - 1)
}

pub fn report(g: &G, e: &CompileError) {
    // Of many errors the first decides, and only once.
    static FIRST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let syntax = *FIRST.get_or_init(|| match mac::syntax::first(g).filter(|s| goes_first(g, e, s)) {
        Some(s) => {
            tell(g, "error", &s);
            true
        }
        None => false,
    });
    if !syntax {
        tell(g, "error", e);
    }
}

/// Is `s`, an error of syntax, told instead of `e`? Not if that is about syntax too and on the same line: it knows more
/// then. Nor if the text cannot be cut into tokens, as with a comment that has no end: rustc does that first.
fn goes_first(g: &G, e: &CompileError, s: &CompileError) -> bool {
    let line = |e: &CompileError| {
        let mut e = e.clone();
        g.blame(&mut e);
        match e.at {
            Some((f, o)) => (f.rank.load(Relaxed), g.line(f, o).0),
            None => (g.order(e.tok).0, g.place(e.tok).0),
        }
    };
    if e.tok == 0 {
        return e.at.is_none();
    }
    line(e) != line(s) || e.code().is_some()
}

pub fn tell(g: &G, level: &str, e: &CompileError) {
    let mut e = e.clone();
    g.blame(&mut e);
    // Without a place: that of the crate.
    let tok = g.srcpos(if e.tok == 0 {
        g.crates.last().map_or(0, |c| c.tok)
    } else {
        e.tok
    });
    let (file, (line, col)) = match e.at {
        Some((f, o)) => (f.path, g.line(f, o)),
        None => (g.cut(tok).map_or(&g.path[..], |c| c.file.path), g.place(tok)),
    };
    let msg = if tok != 0 && e.at.is_none() && g.tok(tok) == lex::odd::SUFFIX {
        lex::SUFFIX
    } else {
        &e.msg
    };
    let label = match &e.more {
        Some(more) if !more.label.is_empty() => format!("\n  = {}", more.label),
        _ => String::new(),
    };
    let code = (level == "error").then(|| e.code()).flatten();
    let call = if tok != 0
        && g.place(tok).0 != 0
        && e.at
            .is_some_and(|(f, o)| !std::ptr::eq(f, g.cut(tok).map_or(f, |c| c.file)) || o != g.offset(tok))
    {
        let (l, c) = g.place(tok);
        format!("\n  = in the macro call at {}:{l}:{c}", g.cut(tok).map_or(&g.path[..], |c| c.file.path))
    } else {
        String::new()
    };
    opts::tell_with(level, code.as_deref(), msg, &format!("\n --> {file}:{line}:{col}{label}{call}"));
}
