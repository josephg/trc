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

/// The textual scope of macros while items are collected. `head`: its last entry in `Shared::scopes` (+ 1). `log`: see
/// `Shared::log`.
#[derive(Default)]
pub struct Scope {
    pub head: u32,
    open: Vec<u32>,
    pub log: Vec<(u32, u32)>,
}

impl Scope {
    pub fn at(head: u32) -> Self {
        Scope { head, ..Default::default() }
    }
    /// `head` holds from position `p` on.
    pub fn log(&mut self, p: u32) {
        self.log.push((p, self.head));
    }
    /// Starts a module; with `keep`, what it defines stays in scope after it.
    pub fn enter(&mut self, keep: bool) {
        self.open.push(if keep { NONE } else { self.head });
    }
    /// Ends it before position `p`.
    pub fn leave(&mut self, p: u32) {
        let h = self.open.pop().unwrap();
        if h == self.head {
            return;
        }
        if h != NONE {
            self.head = h;
        }
        self.log(p);
    }
    /// The file of the module just entered starts at `p`. `keep`: like that of `enter`.
    pub fn start(&mut self, p: u32, keep: bool) {
        if keep {
            if let Some(o) = self.open.last_mut() {
                *o = NONE;
            }
        }
        self.log(p);
    }
    /// The call at `p` waits, and what it defines is to be seen behind it: an entry without a name, which `link` leads
    /// to it later.
    pub fn wait(&mut self, g: &G, p: u32) {
        self.head = g.mac.scopes.extend(&[(NONE, 0, self.head)]) + 1;
        self.log(p);
    }
    /// The last macro of `h`.
    pub fn real(g: &G, mut h: u32) -> u32 {
        while h != 0 && g.mac.scopes[h as usize - 1].0 == NONE {
            h = g.mac.scopes[h as usize - 1].2;
        }
        h
    }
    /// Macro `id` is `name` from position `p` on.
    pub fn define(&mut self, g: &G, name: u32, id: u32, p: u32) {
        self.head = g.mac.scopes.extend(&[(name, id, self.head)]) + 1;
        self.log(p);
    }
}

impl G {
    /// The textual scope of macros at `r`, once all items are collected.
    pub fn scope_at(&self, r: u32) -> u32 {
        let last = |l: &[(u32, u32)]| {
            let i = l.partition_point(|x| x.0 <= r);
            if i == 0 {
                None
            } else {
                Some(l[i - 1].1)
            }
        };
        if self.mine(r) {
            last(&self.mac.log)
        } else if let Some(l) = self.left_by(r) {
            last(if r < X0 { l.macro_scopes() } else { l.log.1 })
        } else {
            self.mac.logs.iter().rev().find_map(|l| last(if r < X0 { l.0 } else { l.1 }))
        }
        .unwrap_or(0)
    }
}
