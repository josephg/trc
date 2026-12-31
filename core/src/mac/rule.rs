//! A macro as it is kept: each rule is two short programs, one that matches the arguments of a call (`Take`) and one
//! that writes the expansion (`Put`).
use super::*;
use std::ops::Index;

/// A variable of a rule, by its number among them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct VarId(pub u32);

/// A `$(..)` in the matcher of a rule, likewise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct RepeatId(pub u32);

/// One step of a matcher. A repetition is `Repeat`, what is repeated, and then either `Again`, or `Separator` and
/// `AfterSeparator`.
#[derive(Clone, Copy, Debug)]
pub(super) enum Take {
    Token(u32),
    /// A name, in a program where some name is raw: with its place, for `G::rawed`.
    Name {
        name: u32,
        at: u32,
    },
    /// A bracket of this kind.
    Open(u32),
    /// `behind`: the first step after the repetition.
    Repeat {
        id: RepeatId,
        behind: u32,
        is_optional: bool,
    },
    /// Once more from step `first` on, or not. `is_once`: it was `$(..)?`.
    Again {
        id: RepeatId,
        first: u32,
        is_once: bool,
    },
    Separator(u32),
    AfterSeparator {
        id: RepeatId,
        first: u32,
    },
    Fragment(Fragment, VarId),
    End,
}

/// One step of a writer.
#[derive(Clone, Debug)]
pub(super) enum Put {
    /// Tokens copied as they are, brackets with their partners.
    Run(Range<u32>),
    /// A bracket of this kind, whose partner is step `close`.
    Open {
        kind: u32,
        close: u32,
    },
    Close(u32),
    Variable(VarId, Placing),
    /// What is up to step `end`, as often as these variables say. `separator`: its token.
    Repeat {
        end: u32,
        separator: Option<u32>,
        variables: Vec<VarId>,
    },
    /// `$crate`, by the place of the `crate`.
    Crate(u32),
    /// A fragment of another macro, from its `NTO` to behind its `NTC`, that is in the body of this one.
    Fragment(Range<u32>),
    /// `${count($x, depth)}`. For this and the next ones `at` is the place of the name.
    Count {
        variable: VarId,
        depth: u32,
        at: u32,
    },
    /// `${index(depth)}`
    Index {
        depth: u32,
        at: u32,
    },
    /// `${len(depth)}`
    Len {
        depth: u32,
        at: u32,
    },
    /// `${concat(..)}` and `${concat_str(..)}`
    Concat {
        at: u32,
    },
}

pub(super) struct Variable {
    pub name: u32,
    /// The expansion that wrote the name, see `G::ctx`.
    pub written_by: Option<Context>,
    pub kind: Fragment,
    /// Repetitions around it.
    pub depth: u32,
    /// The first of its `depth` lists in `Matched`.
    pub lists: u32,
}

pub(super) struct Repeat {
    /// Repetitions around it.
    pub depth: u32,
    /// The variables in it, also deeper within.
    pub variables: Vec<VarId>,
}

#[derive(Default)]
pub(super) struct Rule {
    pub takes: Vec<Take>,
    pub puts: Vec<Put>,
    pub variables: Vec<Variable>,
    pub repeats: Vec<Repeat>,
    /// How many lists `Matched` has for all its variables together.
    pub lists: u32,
    /// Fragments that it takes and does not use.
    pub unused: Vec<VarId>,
    /// Where in what it writes there is an `r#name`, once it has written something: before, places in the source may
    /// not be known yet.
    raws: std::sync::OnceLock<Vec<u32>>,
}

impl Index<VarId> for Rule {
    type Output = Variable;
    #[inline]
    fn index(&self, id: VarId) -> &Variable {
        &self.variables[id.0 as usize]
    }
}

impl Index<RepeatId> for Rule {
    type Output = Repeat;
    #[inline]
    fn index(&self, id: RepeatId) -> &Repeat {
        &self.repeats[id.0 as usize]
    }
}

impl Rule {
    /// All variables with their numbers.
    pub fn each_variable(&self) -> impl Iterator<Item = (VarId, &Variable)> {
        (0..).map(VarId).zip(&self.variables)
    }
    pub fn raws(&self, g: &G) -> &[u32] {
        let find = || {
            let runs = self.puts.iter().filter_map(|put| match put {
                Put::Run(run) => Some(run.clone()),
                _ => None,
            });
            runs.flatten().filter(|q| g.is_raw(*q)).collect()
        };
        self.raws.get_or_init(find)
    }
}

/// What a macro is, if not one by rules.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Native {
    /// It has rules.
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
    /// `#[rustc_builtin_macro]`: what the compiler has under this name.
    Item,
    /// The same, `panic!` of std: it takes any value where that of core takes texts.
    StdPanic,
    // Programs of their own, see pm.rs.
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
    pub(super) rules: Vec<Rule>,
    pub native: Native,
    /// Number of expansions that the definition is in: within its fn, or else within the source.
    pub(super) depth: u32,
    pub exported: bool,
    /// `#[macro_export(local_inner_macros)]`: macros called by name in its rules are those at the root of its crate.
    pub inner: bool,
    /// Where it is defined, as `DefinedIn` packs that: the module of a `macro` has its number only later.
    pub(super) defined_in: AtomicU32,
    /// The different contexts of the tokens of the body, `None` for all from the source.
    pub ctxs: Vec<Option<Context>>,
    /// Outside of fns: where it comes in the order of the source, see `X::until`.
    pub order: AtomicU32,
    /// Is there a `macro_rules` in its rules?
    pub(super) defines: bool,
    /// The names of the other macros that are called there.
    pub(super) calls: Vec<u32>,
    /// Does it call what a variable names, `$name!(..)`?
    pub calls_named: bool,
    /// Can it be seen in its rules that they make items?
    pub items: bool,
    /// Its opening bracket, or 0; of a foreign one, the symbol of a text: the path of its program and its helper
    /// attributes.
    pub open: u32,
    /// The symbol that `$crate` becomes: that of the crate it is in.
    pub(super) dollar: u32,
}

impl Macro {
    pub(super) fn new(name: u32, native: Native, depth: u32, defined_in: DefinedIn) -> Self {
        Macro {
            name,
            rules: vec![],
            native,
            depth,
            exported: false,
            inner: false,
            defined_in: defined_in.pack().into(),
            ctxs: vec![],
            order: 0.into(),
            defines: false,
            items: false,
            calls: vec![],
            calls_named: false,
            open: 0,
            dollar: 0,
        }
    }
    pub fn defined_in(&self) -> DefinedIn {
        DefinedIn::read(self.defined_in.load(Relaxed))
    }
    pub fn set_defined_in(&self, defined_in: DefinedIn) {
        self.defined_in.store(defined_in.pack(), Relaxed);
    }
    /// Can it be seen in the rules that expansions define macros? `known`: names of macros that do.
    pub fn makes(&self, known: &[bool]) -> bool {
        self.defines || self.calls.iter().any(|c| known[*c as usize])
    }
    /// The same without what it calls.
    pub fn defines(&self) -> bool {
        self.defines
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
    /// `DefinedIn`, packed.
    pub defined_in: u32,
    pub depth: u32,
    pub exported: bool,
    pub inner: bool,
    pub items: bool,
    /// Is it a `macro`?
    pub path: bool,
    pub native: Native,
}
crate::zeroed_by! { Native = Native::No; }
crate::zeroed! { MDef { name open defined_in depth exported inner items path native } }

impl Macro {
    /// One with `#[rustc_builtin_macro]`, whatever its rules are.
    pub fn builtin(name: u32, depth: u32) -> Self {
        Macro { ctxs: vec![None], ..Macro::new(name, Native::Item, depth, DefinedIn::Items) }
    }
    /// One that is in a program of its own. It may make items wherever it is called.
    pub fn foreign(name: u32, native: Native, open: u32) -> Self {
        Macro {
            ctxs: vec![None],
            open,
            exported: true,
            items: native == Native::Bang,
            ..Macro::new(name, native, 0, DefinedIn::Items)
        }
    }
    pub fn def(&self) -> MDef {
        MDef {
            name: self.name,
            open: self.open,
            defined_in: self.defined_in().pack(),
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
            define(self, x.name, x.open, DefinedIn::read(x.defined_in), x.depth)
        } else {
            Macro {
                ctxs: vec![None],
                open: x.open,
                ..Macro::new(x.name, x.native, x.depth, DefinedIn::read(x.defined_in))
            }
        };
        (m.exported, m.inner) = (x.exported, x.inner);
        // Another thread may do the same.
        let m: &'static Macro = Box::leak(Box::new(m));
        self.mac.list.row(i).set(m);
        m
    }
}
