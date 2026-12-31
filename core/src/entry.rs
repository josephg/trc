//! What the program starts with: `main`, the tests of `--test`, or the macros of a crate of macros.
use crate::lex::Token;
use crate::{
    attr,
    glob::{self, *},
    lex, mac,
};

/// Checks what the crate has to start with, and gives the fn that the program calls first, `G::start`, its signature.
/// Is there a `main` in a program that has the real library, but not std, which would call it?
pub fn check(g: &G, lib: bool) -> bool {
    if g.procmac.peek() {
        macro_crate(g);
    }
    if g.procmac.peek() && !g.testing.peek() {
        start(g, None, true);
    } else if g.testing.peek() {
        tests(g);
        if !g.feat(Feature::NoMain) {
            // Only native programs get the arguments that way.
            start(g, None, g.pw == 8);
        }
    } else if !lib
        && g.start.peek().is_none()
        && g.firsts.lock().unwrap().iter().any(|x| x.1 >= crate::linknames::FIRST)
    {
        crate::fail::unsupported(0, "unsupported: code that runs before `main`, in a program without that of Rust");
    } else if !lib && g.main.peek().is_some() && !g.feat(Feature::NoMain) {
        return main_fn(g);
    }
    false
}

/// `G::start` is `fn(isize, *const *const u8) -> isize`, or without parameters if not `args`. `at`: where its body is,
/// if not where it is itself.
fn start(g: &G, at: Option<u32>, args: bool) {
    let f = g.fns.at(g.start.peek().unwrap());
    let l = if args {
        vec![t::ISIZE, g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR)]
    } else {
        vec![]
    };
    f.code = FnCode::Start(at.unwrap_or(f.sig)).into();
    (f.params, f.ret) = (g.add_list(&l), t::ISIZE);
}

fn main_fn(g: &G) -> bool {
    let f = g.fns[g.main.peek().unwrap()];
    let not_allowed = |at: u32, what: &str| fail(at, format!("`main` function is not allowed to {what}"));
    if f.asyn {
        not_allowed(f.sig, "be `async`");
    }
    if f.feat {
        not_allowed(f.sig, "have `#[target_feature]`");
    }
    if f.track {
        not_allowed(attr::attr_of(g, f.sig - 1, "track_caller"), "be `#[track_caller]`");
    }
    if f.gt != 0 || matches!(g.tok(f.sig - 1), lex::k::GT | lex::k::SHR) {
        not_allowed(f.sig - 1, "have generic parameters");
    }
    if g.find_where(f.sig) != 0 {
        not_allowed(f.sig, "have a `where` clause");
    }
    if f.params.len() != 0 {
        fail(f.sig, "`main` function has wrong type");
    }
    if f.cabi || f.unsaf {
        fail(f.sig, "`main` function has wrong type");
    }
    let real = g.real_std("rt", "lang_start", 1).is_some();
    if real {
        let tr = termination(g);
        // An opaque type is looked at in the call.
        if tr.is_none_or(|tr| f.opaques.is_none() && f.ret != t::UNIT && !g.holds(tr.into(), f.ret, 0)) {
            CompileError::new(f.sig, format!("`main` has invalid return type `{}`", g.tyname(f.ret))).with_code(277).raise();
        }
    }
    let needs_std = (!real || g.unseen.std.is_some()) && g.lang[La::VALIST as usize].peek() != 0;
    if real {
        start(g, Some(f.sig), g.target.os != "wasi");
        g.main.put(g.start.peek());
    }
    needs_std
}

/// The trait `Termination` of std, or `NONE`.
fn termination(g: &G) -> Option<TraitId> {
    g.real_std("process", "Termination", 0).map(|t| TraitId::at(di(t) as u32))
}

/// May the fns with `#[test]` and `#[bench]` be called as such?
fn tests(g: &G) {
    for t in &g.test_fns() {
        let f = g.fns[t.f];
        let head = || attr::head_of(g, f.sig - 1);
        if f.self_ty != Ty::NONE || !f.home.is_own() {
            fail(t.at, "the `#[test]` attribute may only be used on a free function");
        }
        if f.asyn {
            fail(t.at, "async functions cannot be used for tests");
        }
        if t.flags & BENCH != 0 {
            if f.params.len() != 1 {
                fail(head(), "functions used as benches must have signature `fn(&mut Bencher) -> impl Termination`");
            }
            let x = g.list(f.params)[0];
            let (by, of) = if mods(x) == 0 { (0, x) } else { g.deref(x) };
            if by != MUTREF || g.adt(of).is_none_or(|a| g.name(a.name) != "Bencher") {
                mismatched(f.sig, format!("expected `&mut Bencher`, found `{}`", g.tyname(x)));
            }
        } else if f.params.len() != 0 {
            fail(head(), "functions used as tests can not have any arguments");
        }
        if f.is_generic() {
            fail(head(), "functions used as tests can not have any non-lifetime generic parameters");
        }
        let arrow = f.sig + g.tok(f.sig).payload() + 1;
        if t.flags & (BENCH | SHOULD_PANIC) == SHOULD_PANIC && g.tok(arrow) == lex::k::ARROW {
            fail(head(), "functions using `#[should_panic]` must return `()`");
        }
        if f.opaques.is_none()
            && f.ret != t::UNIT
            && f.ret != t::NEVER
            && !termination(g).is_some_and(|tr| g.holds(tr.into(), f.ret, 0))
        {
            CompileError::new(f.sig, format!("`main` has invalid return type `{}`", g.tyname(f.ret))).with_code(277).raise();
        }
    }
}

/// What a crate of macros may have in it, and the signatures of its macros.
#[cold]
fn macro_crate(g: &G) {
    use lex::{k, kw, s};
    let is_pub = |p: u32| g.tok(p) == kw(s::PUB) && g.tok(p + 1).kind() != k::LP;
    let macs = g.mac_fns();
    if !g.testing.peek() {
        let fns = g.fns.slice(g.base.fns, g.own_fns().len()).iter().enumerate();
        let fns = fns
            .filter(|(i, f)| {
                f.module == g.root.peek()
                    && f.self_ty == Ty::NONE
                    && f.home.is_own()
                    && f.is_written()
                    && f.has_body()
                    && quals(g, f).is_some_and(|q| is_pub(q - 1))
                    && !macs.iter().any(|m| m.f == g.base.fns.nth(*i as u32))
            })
            .map(|(_, f)| f.sig - 1);
        let adts = g
            .adts
            .slice(g.base.adts, g.own_adts().len())
            .iter()
            .filter(|a| a.module == g.root.peek() && a.vis == ModId::TOP)
            .map(|a| a.tok);
        let uses = (0..g.imports.len())
            .map(|i| &g.imports[i])
            .filter(|i| i.module == g.root.peek() && i.vis == ModId::TOP && i.flags & glob::XCRATE == 0)
            .map(|i| i.tok);
        if let Some(p) = fns.chain(adts).chain(uses).min() {
            fail(
                p,
                "`proc-macro` crate types currently cannot export any items other than functions tagged with \
                `#[proc_macro]`, `#[proc_macro_derive]`, or `#[proc_macro_attribute]`",
            );
        }
    }
    let exported = (g.base.macs as usize..g.mac.list.len())
        .map(|i| g.mac_of(i))
        .filter(|m| m.exported && g.own(m.open) && g.tok(m.open - 2) != kw(s::MACRO));
    if let Some(p) = exported.map(|m| m.open - 3).min() {
        fail(p, "cannot export macro_rules! macros from a `proc-macro` crate type currently");
    }
    let ts = g.token_stream();
    for m in &macs {
        let (mf, n) = (g.fns[m.f], ["", "proc_macro", "proc_macro_attribute", "proc_macro_derive"][m.kind as usize]);
        if mf.module != g.root.peek() || mf.self_ty != Ty::NONE || !mf.home.is_own() {
            fail(mf.sig, format!("functions tagged with `#[{n}]` must currently reside in the root of the crate"));
        }
        if !quals(g, &mf).is_some_and(|q| is_pub(q - 1)) {
            fail(mf.sig, format!("functions tagged with `#[{n}]` must be `pub`"));
        }
        if m.kind == 2 && matches!(&m.name[..], "cfg" | "cfg_attr") {
            fail(mf.sig, format!("name `{}` is reserved in attribute namespace", m.name));
        }
        // Its own parameters may stand for a `TokenStream`.
        let l = g.list(mf.params);
        let fits = l.iter().chain([&mf.ret]).all(|t| {
            let t = g.settled(*t);
            t == ts || matches!(g.itself(t), Some(Tk::Param(..)))
        });
        if mf.unsaf || mf.cabi || mf.asyn || l.len() != 1 + (m.kind == 2) as usize || !fits {
            fail(
                mf.sig,
                format!(
                    "{} macro has incorrect signature",
                    ["", "function-like proc", "attribute proc", "derive proc"][m.kind as usize]
                ),
            );
        }
    }
    for (i, m) in macs.iter().enumerate() {
        // Where it says its name.
        let mine = if m.kind == 3 { m.at + 2 } else { g.fns[m.f].sig - 1 };
        let other = g.names.get(g.root.peek(), mac::MACSYM | g.tok(mine).payload()).ty;
        let at = if macs[..i].iter().any(|x| x.name == m.name) {
            mine
        } else if dk(other) == d::MACRO && g.own(g.mac_of(di(other)).open) {
            g.mac_of(di(other)).open.max(mine)
        } else {
            continue;
        };
        fail(at, format!("the name `{}` is defined multiple times", m.name));
    }
}

/// Where `const unsafe extern "C" fn` of `f` begins.
fn quals(g: &G, f: &Func) -> Option<u32> {
    use lex::{kw, s};
    let mut q = g.fn_word(f)?;
    while g.tok(q - 1).kind() == lex::k::STR
        || [s::UNSAFE, s::EXTERN, s::CONST, s::ASYNC]
            .iter()
            .any(|k| g.tok(q - 1) == kw(*k))
    {
        q -= 1;
    }
    Some(q)
}
