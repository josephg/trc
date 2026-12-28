//! What all threads know about macros, apart from the tokens.
use super::*;

/// A call whose macro was found although something before it might still define another one.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Passed {
    pub call: u32,
    pub name: u32,
    pub scope: TextScope,
    /// `Macro::open` of what was found.
    pub open: u32,
}

/// What all threads know about macros, apart from the tokens.
pub struct Shared {
    /// End of the token space that is taken, and of the part of it that holds items; the rest is private to one worker.
    pub xnext: One<Alone<AtomicUsize>>,
    /// Where `mark` was called last: this crate gets nothing below that. In a project others give back what they have
    /// taken before, at any time.
    pub mark: AtomicUsize,
    /// How much of it this crate has taken.
    pub taken: AtomicUsize,
    /// Pieces, or what is left of them, that evaluators of this crate have had and no `X` writes to: from .. to.
    pub(super) spare: std::sync::Mutex<Vec<(u32, u32)>>,
    /// Only with `DERUST_STRICT`: the pieces that an `X` may still write to.
    pub(super) held: std::sync::Mutex<Vec<(u32, u32)>>,
    /// Where expansions lie that nobody writes over any more, from .. to.
    pub(super) kept: std::sync::Mutex<Vec<(u32, u32)>>,
    pub xitems: AtomicU32,
    /// End of the text of literals made by macros.
    pub text: One<Alone<AtomicUsize>>,
    /// The features of the crate that have a bit, the names of all, and what has to have one.
    pub feats: unstable::Found,
    pub named: std::sync::Mutex<Vec<u32>>,
    pub needs: std::sync::Mutex<Vec<unstable::Use>>,
    /// Where the crate starts: its first `#![..]`.
    pub top: AtomicU32,
    /// `#![recursion_limit]`
    pub limit: AtomicU32,
    /// Items that a `cfg` cuts out: see syntax.rs.
    pub cut: std::sync::Mutex<Vec<(u32, syntax::Around)>>,
    /// All macros outside of fns. Any thread may add some, their numbers get nowhere.
    /// Those of an image are null until somebody asks for them: see `G::mac_of`.
    pub list: VArr<ToldRef<Macro>>,
    pub defs: VArr<MDef>,
    /// Is there a `macro` that is not built in?
    pub decls: Told<bool>,
    /// Nothing waits any more for names that a `use` in a body brings.
    pub last: std::sync::atomic::AtomicBool,
    /// The items and imports of the source are, those that macros make come later.
    pub entered: std::sync::atomic::AtomicBool,
    /// Items whose names a `macro` wrote: module, name; 0 for all that a glob import finds.
    pub own: Phase<std::collections::HashSet<(u32, u32)>>,
    /// Have the macros of `core` been entered?
    pub core: Told<bool>,
    /// Is there a `#[macro_use] extern crate`? Its macros are under `EXT | MACSYM | name` in the root.
    pub uses: Told<bool>,
    /// The entries of textual scopes, see `TextScope`.
    pub scopes: VArr<ScopeEntry>,
    /// From which token position on which scope (its `bits`) holds, until the next entry or the end of that
    /// expansion. Sorted once all items are collected.
    pub log: Phase<Vec<(u32, u32)>>,
    /// The same of each crate of an image, one after the other: in its text and in expansions.
    pub logs: Phase<Vec<(&'static [(u32, u32)], &'static [(u32, u32)])>>,
    /// Names that an import gives and that a macro has which may make items.
    pub covers: SetOnce<Vec<u32>>,
    /// Names of macros that make items, or may, which a `pub use a as b` of a crate gave them: each with the root of
    /// that crate.
    pub renamed: Phase<Vec<(u32, u32)>>,
    /// Per symbol: does a macro of this name make items? Only used for calls in bodies; empty if there are none.
    pub items: SetOnce<Vec<bool>>,
    /// Those of `items` that are there only because nothing known defines them.
    pub guess: SetOnce<Vec<bool>>,
    /// More of them, out of the files that a macro has `mod x;` for. Are there any?
    pub more: std::sync::Mutex<Vec<u32>>,
    pub grown: std::sync::atomic::AtomicBool,
    /// Calls in bodies that were expanded to find the items they make: position, first token, end. Sorted once all
    /// items are collected.
    pub made: Phase<Vec<(u32, u32, u32)>>,
    /// Calls whose macro was found behind another one that was still to be expanded.
    pub passed: std::sync::Mutex<Vec<Passed>>,
    /// Can this crate be led to macros that are programs of their own, `pm::reached_from`? Then: the names of their
    /// attributes, and of the helpers of their derives; those derives of the library that one of them has the name of,
    /// as bits.
    pub procs: Told<bool>,
    pub attrs: SetOnce<Vec<String>>,
    pub helpers: SetOnce<Vec<String>>,
    /// What attribute macros made, from .. to, of items with derives before them, and these: see `helped`.
    pub helped: std::sync::Mutex<Vec<(u32, u32, Vec<&'static Macro>)>>,
    pub shadow: Told<u32>,
    /// Items that wait for macros in or before them, by module and name. What a glob brings under such a name is
    /// not what is meant.
    pub awaited: std::sync::RwLock<std::collections::HashSet<(u32, u32)>>,
    /// Per symbol: 1 if some macro is imported or exported under this name.
    pub paths: VArr<Told<u8>>,
}

impl Shared {
    /// The derives before the attribute macro that has made the code at `q`: their helper attributes mean the same
    /// there.
    #[cold]
    pub fn helped(&self, q: u32) -> Vec<&'static Macro> {
        self.helped
            .lock()
            .unwrap()
            .iter()
            .find(|x| (x.0..x.1).contains(&q))
            .map_or(vec![], |x| x.2.clone())
    }
    /// Text from `text` on, for at most `n` macros and symbols.
    pub fn new(text: usize, n: usize) -> Self {
        Shared {
            spare: Default::default(),
            held: Default::default(),
            kept: Default::default(),
            covers: SetOnce::new(vec![]),
            renamed: Phase::new(vec![]),
            last: false.into(),
            entered: false.into(),
            xnext: One::new(Alone(AtomicUsize::new(X0 as usize))),
            mark: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
            xitems: AtomicU32::new(0),
            top: AtomicU32::new(0),
            text: One::new(Alone(AtomicUsize::new(text))),
            limit: AtomicU32::new(128),
            cut: Default::default(),
            feats: Default::default(),
            named: Default::default(),
            decls: Told::new(false),
            own: Default::default(),
            needs: Default::default(),
            list: VArr::new(n),
            defs: VArr::new(n),
            core: Told::new(false),
            uses: Told::new(false),
            scopes: VArr::new(n),
            log: Phase::new(vec![]),
            passed: Default::default(),
            logs: Phase::new(vec![]),
            items: SetOnce::new(vec![]),
            guess: SetOnce::new(vec![]),
            more: Default::default(),
            grown: false.into(),
            made: Phase::new(vec![]),
            procs: Told::new(false),
            attrs: Default::default(),
            helpers: Default::default(),
            helped: Default::default(),
            awaited: Default::default(),
            shadow: Told::new(0),
            paths: VArr::new(n),
        }
    }
    /// May a macro called `sym` make items?
    #[inline]
    pub fn makes(&self, sym: u32) -> bool {
        self.items.get(sym as usize) == Some(&true)
            || self.grown.load(Relaxed) && self.more.lock().unwrap().contains(&sym)
    }
    pub fn no_items(&self) -> bool {
        self.items.is_empty() && !self.grown.load(Relaxed)
    }
    pub fn add(&self, m: &'static Macro) -> u32 {
        self.list.add(ToldRef::new(Some(m)))
    }
}
