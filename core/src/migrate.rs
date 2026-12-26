//! The lint `rust_2021_incompatible_closure_captures`: before edition 2021 a closure captures all of each variable,
//! since then only the parts that it uses. That may change when the rest is dropped, and whether the closure is `Send`,
//! `Clone` and so on. See `compute_2229_migrations` of rustc. Also `if_let_rescope`.
use super::{
    clo::{MOVE_, WRITE},
    *,
};

/// What changes for a closure, as bits.
pub const DROPS: u8 = 1;
pub const TRAITS: u8 = 2;
/// Types of the library that have a `drop` which only frees memory: when that is does not matter, only when what they
/// hold is dropped.
const FREES: [&str; 14] = [
    "Box",
    "Vec",
    "Rc",
    "Arc",
    "String",
    "CString",
    "VecDeque",
    "LinkedList",
    "BTreeMap",
    "IntoIter",
    "HashMap",
    "HashSet",
    "Repr",
    "BTreeSet",
];

/// A captured part of a variable: its type, where it begins and how it is captured, `MOVE_` for a value.
pub struct Part {
    pub ty: Ty,
    pub off: u64,
    pub mode: u8,
}

/// What the drop of a value does.
enum Dropped {
    /// It has a `drop` of its own that does more than to free memory.
    Itself,
    /// It frees memory, and drops values of these types.
    Held(Vec<Ty>),
    /// It drops these fields, see `G::drop_fields`.
    Fields(Vec<(u32, u32, Ty)>),
}

impl Fx<'_> {
    /// Does it matter when a value of type `t` is dropped?
    fn drop_matters(&self, t: Ty) -> bool {
        self.holds_drop(t, &mut std::collections::HashSet::new())
    }
    /// The same. `seen`: the types that were looked at, as `Expr` holds a `Box<Expr>`.
    fn holds_drop(&self, t: Ty, seen: &mut std::collections::HashSet<Ty>) -> bool {
        if !self.g.needs_drop(t) || !seen.insert(t) {
            return false;
        }
        match self.dropped(t) {
            Dropped::Itself => true,
            Dropped::Held(of) => of.into_iter().any(|x| self.holds_drop(x, seen)),
            Dropped::Fields(of) => of.into_iter().any(|x| self.holds_drop(x.2, seen)),
        }
    }
    /// The values in one of type `t` at `at`, itself or what can be moved out of it, that have a `drop` for which it
    /// matters when it is called: where they are and their types.
    fn drops_in(&self, t: Ty, at: u64, l: &mut Vec<(u64, Ty)>) {
        if !self.g.needs_drop(t) {
            return;
        }
        match self.dropped(t) {
            Dropped::Itself => l.push((at, t)),
            Dropped::Held(_) => {
                if self.drop_matters(t) {
                    l.push((at, t));
                }
            }
            Dropped::Fields(of) => {
                for (_, i, f) in of {
                    self.drops_in(f, at + self.g.field_off(t, i), l);
                }
            }
        }
    }
    /// What happens when a value of type `t`, which needs drop, is dropped.
    fn dropped(&self, t: Ty) -> Dropped {
        let g = self.g;
        let fields = g.drop_fields(t);
        let Some(a) = g.adt(t) else {
            return if fields.is_empty() {
                Dropped::Itself
            } else {
                Dropped::Fields(fields)
            };
        };
        let marked = || {
            g.tok(crate::attr::attr_of(g, a.tok, "rustc_insignificant_dtor")) == k::HASH && g.feat(crate::mac::RUSTC)
        };
        if g.in_lib(a.module) && FREES.contains(&g.name(a.name)) || g.own(a.tok) && marked() {
            return Dropped::Held(match g.tys[t as usize] {
                Tk::App(_, s, n) => g.tylist.slice(s as usize, n as usize).to_vec(),
                _ => vec![],
            });
        }
        if a.drop != 0 {
            Dropped::Itself
        } else {
            Dropped::Fields(fields)
        }
    }
    /// Which of `Clone` and the auto traits that a closure may have does type `t` have? A bit for each; the second
    /// number has those that it may have.
    fn traits_kept(&mut self, t: Ty) -> (u8, u8) {
        let g = self.g;
        let names = ["Send", "Sync", "Unpin", "UnwindSafe", "RefUnwindSafe"];
        let (mut sure, mut maybe) = (0, 0);
        let mut add = |bit: usize, r: u8| {
            sure |= ((r == 2) as u8) << bit;
            maybe |= ((r != 0) as u8) << bit;
        };
        add(7, self.builtin(CLONE, t));
        for tr in 0..g.traits.len() as u32 {
            if !g.is_auto(tr) || !g.in_core(g.traits[tr as usize].module) {
                continue;
            }
            if let Some(i) = names.iter().position(|n| *n == g.name(g.traits[tr as usize].name)) {
                add(i, self.auto_in(tr, t));
            }
        }
        (sure, maybe)
    }
    /// What changes for a closure that uses these parts of a variable of type `t`. `mv`: it is a `move` closure.
    #[cold]
    #[inline(never)]
    pub(super) fn capture_changes(&mut self, t: Ty, parts: &[Part], mv: bool) -> u8 {
        let t = self.norm(t, true);
        if mods(t) != 0 || !self.conc(t) || self.g.hasj(t) || self.unsized_(t) {
            return 0;
        }
        // Not used at all, as in `let _ = x`.
        if parts.is_empty() {
            return if mv && self.drop_matters(t) { DROPS } else { 0 };
        }
        if parts
            .iter()
            .any(|x| x.ty == NONE || x.ty == t && x.off == 0 || !self.conc(x.ty))
        {
            return 0;
        }
        // What is left behind if the parts that are moved go. Of several without a size at the same place it is known
        // how many are.
        let (mut due, mut moved) = (vec![], vec![]);
        for x in parts.iter().filter(|x| x.mode == MOVE_) {
            self.drops_in(x.ty, x.off, &mut moved);
        }
        if parts.iter().any(|x| x.mode == MOVE_) {
            self.drops_in(t, 0, &mut due);
        }
        let mut changes = 0;
        for x in moved {
            if let Some(i) = due.iter().position(|y| *y == x) {
                due.swap_remove(i);
            }
        }
        if !due.is_empty() {
            changes |= DROPS;
        }
        let how = |fx: &Self, t: Ty, mode: u8| match mode {
            MOVE_ => t,
            WRITE => fx.ptr_to(t, MUTREF),
            _ => fx.ptr_to(t, REF),
        };
        let all = how(self, t, parts.iter().map(|x| x.mode).max().unwrap());
        let had = self.traits_kept(all).0;
        for x in parts {
            let part = how(self, x.ty, x.mode);
            if had & !self.traits_kept(part).1 != 0 {
                changes |= TRAITS;
            }
        }
        changes
    }
    #[cold]
    pub(super) fn tell_changes(&self, tk: u32, changes: u8) {
        let what = match changes {
            DROPS => "drop order",
            TRAITS => "which traits the closure implements",
            _ => "drop order and which traits the closure implements",
        };
        self.g.lint.note(
            self.g,
            tk,
            crate::lint::l::rust_2021_incompatible_closure_captures,
            format!("changes to closure capture in Rust 2021 will affect {what}"),
        );
    }
    /// The lint `if_let_rescope`: since 2024 the temporaries of the condition with the `let` at `q` are dropped before
    /// the `else`. `due`: how much was due before it.
    #[cold]
    pub(super) fn rescopes(&self, q: u32, due: usize) -> bool {
        let g = self.g;
        if !g.lint.wants(crate::lint::l::if_let_rescope) || self.y24(q) {
            return false;
        }
        let matters = self.d.temporaries(due).any(|t| {
            let t = self.norm(t, false);
            self.conc(t) && !g.hasj(t) && self.drop_matters(t)
        });
        if matters {
            g.lint.note(
                g,
                q,
                crate::lint::l::if_let_rescope,
                "`if let` assigns a shorter lifetime since Edition 2024".into(),
            );
        }
        matters
    }
}
