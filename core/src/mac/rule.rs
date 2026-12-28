//! A macro as it is kept: each rule is two short programs, one that matches (`Op`) and one that writes (`Out`).
use super::*;

/// One step of a matcher. Repetitions: `Seq`, what is repeated, then `Again` or `Sep`, `After`.
#[derive(Clone, Copy, Debug)]
pub(super) enum Op {
    Tok(u32),
    // the same, where some name is raw: with its place, for `G::rawed`
    Name(u32, u32),
    Open(u32),
    Seq { end: u32, id: u32, opt: bool },
    Again { first: u32, id: u32, once: bool },
    Sep(u32),
    After { first: u32, id: u32 },
    Frag(u32, u32),
    End,
}

/// One step of a transcriber. `Run`: tokens copied as they are, brackets with their partners. `Rep` ends before `end`;
/// `sep` is the position of the separator, or 0. `Nt`: an invisible group within the macro's body. `Count`, `Index`,
/// `Len`: variable, depth, where it is. `Concat`: its name.
#[derive(Clone, Copy, Debug)]
pub(super) enum Out {
    Run(u32, u32),
    Open(u32, u32),
    Close(u32),
    Var(u32, u32),
    Rep { end: u32, sep: u32, vars: (u32, u32) },
    Crate(u32),
    Nt(u32, u32),
    Count(u32, u32, u32),
    Index(u32, u32),
    Len(u32, u32),
    Concat(u32),
}

pub(super) struct MVar {
    pub(super) sym: u32,
    /// The expansion that wrote the name, see `G::ctx`.
    pub(super) ctx: Option<Context>,
    pub(super) kind: u32,
    pub(super) depth: u32,
    pub(super) base: u32, // of its levels in `X::lv`
}

pub(super) struct Rep {
    pub(super) depth: u32,
    pub(super) vars: Vec<u32>,
}

pub(super) struct Arm {
    pub(super) ops: Vec<Op>,
    pub(super) out: Vec<Out>,
    pub(super) rvars: Vec<u32>,
    pub(super) vars: Vec<MVar>,
    pub(super) reps: Vec<Rep>,
    pub(super) nlv: usize,
    /// Fragments that it takes and does not use.
    pub(super) idle: Vec<u32>,
    /// Where in what it writes there is an `r#name`, once it has written something: before, places in the source may
    /// not be known yet.
    pub(super) raws: std::sync::OnceLock<Vec<u32>>,
}

impl Arm {
    pub(super) fn raws(&self, g: &G) -> &[u32] {
        let find = || {
            let runs = self.out.iter().filter_map(|o| match o {
                Out::Run(s, n) => Some(*s..s + n),
                _ => None,
            });
            runs.flatten().filter(|q| g.is_raw(*q)).collect()
        };
        self.raws.get_or_init(find)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Native {
    No,
    Stringify,
    Concat,
    Line,
    Column,
    File,
    ModulePath,
    Cfg,
    CompileError,
    CfgSelect,
    Include,
    IncludeStr,
    IncludeBytes,
    Env,
    OptionEnv,
    ConcatBytes,
    // `#[rustc_builtin_macro]`: what the compiler has under this name
    Item,
    // programs of their own, see `pm`
    Derive,
    Attribute,
    Bang,
}

impl Native {
    pub fn foreign(self) -> bool {
        matches!(self, Native::Derive | Native::Attribute | Native::Bang)
    }
}

pub struct Macro {
    pub name: u32,
    pub(super) arms: Vec<Arm>,
    pub native: Native,
    /// Number of expansions that the definition is in: within its fn, or else within the source.
    pub(super) depth: u32,
    pub exported: bool,
    /// `#[macro_export(local_inner_macros)]`: macros called by name in its rules are those at the root of its crate.
    pub inner: bool,
    /// If defined in a fn: index in `X::locals`, else `GLOBAL`, or for a `macro` `HYGIENIC` and its module.
    pub at: AtomicU32,
    /// The different contexts of the tokens of the body, `None` for all from the source.
    pub ctxs: Vec<Option<Context>>,
    /// Outside of fns: where it comes in the order of the source, see `X::until`. Is there a `macro_rules` in its
    /// rules, and what other macros?
    pub order: AtomicU32,
    pub(super) rules: bool,
    pub(super) calls: Vec<u32>,
    /// Does it call what a variable names, `$name!(..)`?
    pub calls_named: bool,
    /// Can it be seen in its rules that they make items?
    pub items: bool,
    /// Its opening bracket; of a foreign one, the symbol of a text: the path of its program and its helper attributes.
    /// The symbol that `$crate` becomes: that of the crate it is in.
    pub open: u32,
    pub(super) dollar: u32,
}

impl Macro {
    pub(super) fn new(name: u32, native: Native, depth: u32, at: u32) -> Self {
        Macro {
            name,
            arms: vec![],
            native,
            depth,
            exported: false,
            inner: false,
            at: at.into(),
            ctxs: vec![],
            order: 0.into(),
            rules: false,
            items: false,
            calls: vec![],
            calls_named: false,
            open: 0,
            dollar: 0,
        }
    }
    /// Can it be seen in the rules that expansions define macros? `known`: names of macros that do.
    pub fn makes(&self, known: &[bool]) -> bool {
        self.rules || self.calls.iter().any(|c| known[*c as usize])
    }
    pub fn rules(&self) -> bool {
        self.rules
    }
    pub fn makes_items(&self, known: &[bool]) -> bool {
        self.items || self.calls.iter().any(|c| known[*c as usize])
    }
}

/// A macro as it is in an image.
#[derive(Clone, Copy)]
pub struct MDef {
    pub name: u32,
    pub open: u32,
    pub at: u32,
    pub depth: u32,
    pub exported: bool,
    pub inner: bool,
    pub items: bool,
    /// Is it a `macro`?
    pub path: bool,
    pub native: Native,
}
crate::zeroed_by! { Native = Native::No; }
crate::zeroed! { MDef { name open at depth exported inner items path native } }

impl Macro {
    /// One with `#[rustc_builtin_macro]`, whatever its rules are.
    pub fn builtin(name: u32, depth: u32) -> Self {
        Macro { ctxs: vec![None], ..Macro::new(name, Native::Item, depth, GLOBAL) }
    }
    /// One that is in a program of its own. It may make items wherever it is called.
    pub fn foreign(name: u32, native: Native, open: u32) -> Self {
        Macro {
            ctxs: vec![None],
            open,
            exported: true,
            items: native == Native::Bang,
            ..Macro::new(name, native, 0, GLOBAL)
        }
    }
    pub fn def(&self) -> MDef {
        MDef {
            name: self.name,
            open: self.open,
            at: self.at.load(Relaxed),
            depth: self.depth,
            exported: self.exported,
            inner: self.inner,
            items: self.items,
            path: false,
            native: self.native,
        }
    }
}

impl G {
    /// Macro `i` outside of fns.
    #[inline]
    pub fn mac_of(&self, i: usize) -> &'static Macro {
        self.mac.list.row(i).get().unwrap_or_else(|| self.old_mac(i))
    }
    #[cold]
    fn old_mac(&self, i: usize) -> &'static Macro {
        let x = self.mac.defs[i];
        let mut m = if x.native == Native::No {
            define(self, x.name, x.open, x.at, x.depth)
        } else {
            Macro { ctxs: vec![None], open: x.open, ..Macro::new(x.name, x.native, x.depth, x.at) }
        };
        (m.exported, m.inner) = (x.exported, x.inner);
        // Another thread may do the same.
        let m: &'static Macro = Box::leak(Box::new(m));
        self.mac.list.row(i).set(m);
        m
    }
}
