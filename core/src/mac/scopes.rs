//! The textual scope of `macro_rules!`: a definition is seen by what comes after it. `Shared::scopes` is a linked list
//! of definitions, and a log says from which position on which entry of it holds.
use super::*;

/// Is `p` in module or block `m`, and in no other module in that? Yes if that is not known, as for a module with a file
/// of its own.
#[cold]
pub(super) fn is_in_module(g: &G, p: u32, m: u32) -> bool {
    // The brackets of a module that has some.
    let open = |k: &Module| if k.block { k.tok } else { k.tok + 1 };
    let holds = |k: &Module| {
        let o = open(k);
        k.tok != 0 && k.tok < X0 && g.tok(o).kind() == k::LC && (o..o + g.tok(o).payload()).contains(&p)
    };
    let mut near = m;
    while g.modules[near as usize].block {
        let k = &g.modules[near as usize];
        if k.tok != 0 && k.tok < X0 && !holds(k) {
            return false;
        }
        near = k.parent;
    }
    let inner = (g.root.peek() as usize + 1..g.modules.len())
        .filter(|i| !g.modules[*i].block && holds(&g.modules[*i]))
        .max_by_key(|i| g.modules[*i].tok);
    let k = &g.modules[near as usize];
    let written = near != g.root.peek() && k.tok != 0 && k.tok < X0 && g.tok(open(k)).kind() == k::LC;
    if written {
        inner == Some(near as usize)
    } else {
        inner.is_none() || near != g.root.peek() && k.tok == 0
    }
}

/// What `macro_rules!` a place in the text sees: the last one defined before it, and through that the others.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub struct TextScope(u32); // the number of a row of `Shared::scopes` + 1

/// A row of `Shared::scopes`: a definition, or a call that may turn out to define something.
#[derive(Clone, Copy)]
pub struct ScopeEntry {
    /// `NONE` for a call.
    name: u32,
    /// The number of the macro in `Shared::list`.
    id: u32,
    before: TextScope,
}
crate::zeroed_by! { TextScope = TextScope(0); }
crate::zeroed! { ScopeEntry { name id before } }

impl ScopeEntry {
    /// The name and the number of the macro that it defines.
    pub fn defines(&self) -> Option<(u32, usize)> {
        (self.name != NONE).then_some((self.name, self.id as usize))
    }
}

impl TextScope {
    /// Nothing is defined yet.
    pub const EMPTY: TextScope = TextScope(0);
    /// For the logs, which images hold as numbers.
    pub fn bits(self) -> u32 {
        self.0
    }
    pub fn of_bits(bits: u32) -> TextScope {
        TextScope(bits)
    }
    fn row(self) -> Option<usize> {
        (self.0 as usize).checked_sub(1)
    }
    /// The scope behind `entry`.
    fn behind(g: &G, entry: ScopeEntry) -> TextScope {
        TextScope(g.mac.scopes.extend(&[entry]) + 1)
    }
    /// What was in scope before the last entry, which there has to be.
    pub fn before(self, g: &G) -> TextScope {
        g.mac.scopes[self.row().unwrap()].before
    }
    /// The last entry sees `before` instead of what it saw.
    pub fn set_before(self, g: &G, before: TextScope) {
        g.mac.scopes.at(self.row().unwrap()).before = before;
    }
    /// The entries from the last one on, each with the scope behind it.
    pub fn entries(self, g: &G) -> impl Iterator<Item = (TextScope, ScopeEntry)> + '_ {
        let mut next = self;
        std::iter::from_fn(move || {
            let scope = next;
            let entry = g.mac.scopes[scope.row()?];
            next = entry.before;
            Some((scope, entry))
        })
    }
    /// The last macro named `sym`.
    pub fn find(self, g: &G, sym: u32) -> Option<usize> {
        self.entries(g)
            .filter_map(|(_, entry)| entry.defines())
            .find(|(name, _)| *name == sym)
            .map(|(_, id)| id)
    }
    /// The same scope without the calls at its end.
    pub fn real(self, g: &G) -> TextScope {
        self.entries(g)
            .find(|(_, entry)| entry.defines().is_some())
            .map_or(TextScope::EMPTY, |(scope, _)| scope)
    }
    /// All entries from row `first` on lead to definitions only.
    pub fn shorten(g: &G, first: u32) {
        for i in first as usize..g.mac.scopes.len() {
            let to = g.mac.scopes[i].before.real(g);
            g.mac.scopes.at(i).before = to;
        }
    }
}

/// The textual scope of macros while items are collected.
#[derive(Default)]
pub struct Scope {
    pub head: TextScope,
    /// For each module around: what is in scope again behind it, or `None` if what it defines stays.
    open: Vec<Option<TextScope>>,
    /// See `Shared::log`.
    pub log: Vec<(u32, u32)>,
}

impl Scope {
    pub fn at(head: TextScope) -> Self {
        Scope { head, ..Default::default() }
    }
    /// `head` holds from position `p` on.
    pub fn log(&mut self, p: u32) {
        self.log.push((p, self.head.bits()));
    }
    /// Starts a module; with `keep`, what it defines stays in scope after it.
    pub fn enter(&mut self, keep: bool) {
        self.open.push((!keep).then_some(self.head));
    }
    /// Ends it before position `p`.
    pub fn leave(&mut self, p: u32) {
        let before = self.open.pop().unwrap();
        if before == Some(self.head) {
            return;
        }
        self.head = before.unwrap_or(self.head);
        self.log(p);
    }
    /// The file of the module just entered starts at `p`. `keep`: like that of `enter`.
    pub fn start(&mut self, p: u32, keep: bool) {
        if keep {
            if let Some(before) = self.open.last_mut() {
                *before = None;
            }
        }
        self.log(p);
    }
    /// The call at `p` waits, and what it defines is to be seen behind it: an entry without a name, which `link` leads
    /// to it later.
    pub fn wait(&mut self, g: &G, p: u32) {
        self.head = TextScope::behind(g, ScopeEntry { name: NONE, id: 0, before: self.head });
        self.log(p);
    }
    /// Macro `id` is `name` from position `p` on.
    pub fn define(&mut self, g: &G, name: u32, id: u32, p: u32) {
        self.head = TextScope::behind(g, ScopeEntry { name, id, before: self.head });
        self.log(p);
    }
}

/// The scope at position `at`, by a log that is sorted.
pub fn logged(log: &[(u32, u32)], at: u32) -> Option<TextScope> {
    let behind = log.partition_point(|entry| entry.0 <= at);
    Some(TextScope::of_bits(log[..behind].last()?.1))
}

impl G {
    /// The textual scope of macros at `r`, once all items are collected.
    pub fn scope_at(&self, r: u32) -> TextScope {
        if self.mine(r) {
            logged(&self.mac.log, r)
        } else if let Some(l) = self.left_by(r) {
            logged(if r < X0 { l.macro_scopes() } else { l.log.1 }, r)
        } else {
            self.mac
                .logs
                .iter()
                .rev()
                .find_map(|l| logged(if r < X0 { l.0 } else { l.1 }, r))
        }
        .unwrap_or_default()
    }
}
