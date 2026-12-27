//! The checks of the borrow checker on the graph that `graph.rs` makes: so far that nothing is used that was moved or
//! never set. The rules are those of `rustc_borrowck` 1.100 (`check_if_path_or_subpath_is_moved` and its neighbours).
//! See docs/research/borrowck.md.
use super::{graph::*, trail::*, *};
use crate::lex::Token;
use std::collections::{HashMap, HashSet};

/// Nothing passes that the checker cannot decide, and it is no error of the program: the compiler stops as with any
/// other bug of its own.
pub(super) const UNDECIDED: &str = "internal compiler error: the borrow checker is undecided";

/// How `G::bck` says what to do.
pub const CHECK: u8 = 1;
/// Also print what is not understood.
pub const SHOW: u8 = 2;
/// Also the trail of each body.
pub const TRAIL: u8 = 3;

struct Error {
    tk: u32,
    msg: String,
    /// The variable that is borrowed as `&mut` though it is not `mut`, or `NONE`.
    of: u32,
}

impl Fx<'_> {
    /// The value of const or static `c` starts at the cursor.
    #[cold]
    #[inline(never)]
    pub fn tl_const(&mut self, c: ConstId) {
        let g = self.g;
        // One number needs no look.
        let plain = matches!(g.tok(self.p).kind(), k::INT..=k::BSTR) && g.tok(self.p + 1) == k::SEMI;
        self.tl_on = !plain && c >= g.base.consts && !g.in_lib(g.consts[c].module);
        self.tl.clear();
        // Nothing of what was read before, which may have failed.
        self.wrong_move.take();
    }
    /// Checks the body or the value called `name`, whose trail is written.
    #[cold]
    #[inline(never)]
    pub fn check_trail(&mut self, name: u32) {
        self.tl_on = false;
        self.tl.flush();
        let at = self.p;
        // The last expression was one that never gets there, as `return e`: before edition 2024 what is in it ends
        // behind the variables all the same.
        let mut rest = std::mem::replace(&mut self.tl.rest, NONE);
        self.tl.passed(&mut rest, at);
        let mut m = Maker::new(self);
        if m.g.bck == TRAIL {
            m.show(name);
        }
        let error = guard(|| m.verdict(name));
        m.end();
        // It may have stopped anywhere.
        if error.is_err() {
            self.tl.spare = None;
        }
        self.p = at;
        match error {
            Ok(None) => self.tell_wrong_move(),
            Ok(Some(e)) => {
                // What a pattern moves is told where the `match` or `let` begins.
                let begins = self.wrong_move.take().filter(|x| {
                    let (a, b) = (self.g.srcpos(x.tok), self.g.srcpos(e.tk));
                    x.msg.starts_with(&e.msg[..e.msg.len().min(16)]) && self.g.place(a).0 != self.g.place(b).0
                });
                fail(begins.map_or_else(|| self.with_stars(e.tk, &e.msg), |x| x.tok), e.msg)
            }
            // This is said of the program: it is asked for here first, if no body goes so deep by itself.
            Err(e) if e.msg.starts_with("overflow evaluating the requirement") => e.raise(),
            Err(e) => {
                self.tell_wrong_move();
                fail(e.tok, format!("{UNDECIDED}: {}", e.msg))
            }
        }
    }
    /// The place that `msg` names begins with as many `*`: those are before `tk`.
    fn with_stars(&self, tk: u32, msg: &str) -> u32 {
        let stars = msg
            .split('`')
            .nth(1)
            .map_or(0, |name| name.len() - name.trim_start_matches('*').len()) as u32;
        if stars != 0 && tk > stars && (tk - stars..tk).all(|q| self.g.tok(q) == k::STAR) {
            tk - stars
        } else {
            tk
        }
    }
    /// See `Fx::tell_later`.
    fn tell_wrong_move(&self) {
        if let Some(e) = self.wrong_move.take() {
            e.raise();
        }
    }
}

impl Maker<'_, '_> {
    /// The error of the body called `name`, if there is one.
    fn verdict(&mut self, name: u32) -> Option<Error> {
        let straight = self.straight();
        let vain = self.g.lint.may_want(crate::lint::l::unused_mut) && self.maybe_vain_mut();
        if !straight || vain || self.g.bck >= SHOW {
            self.read();
        }
        if self.g.bck >= SHOW {
            self.report(name);
        }
        if let Some(e) = self.not_understood() {
            return Some(e);
        }
        if vain {
            for i in 0..self.w.done.len() {
                let gr = std::mem::take(&mut self.w.done[i]);
                self.note_muts(&gr);
                self.w.done[i] = gr;
            }
        }
        let error = self.check(straight);
        if straight && error.is_some() && self.w.done.is_empty() {
            self.read();
            if let Some(e) = self.not_understood() {
                return Some(e);
            }
        }
        error
    }
    /// Something in the body that the checker cannot read. It is an error, as nothing passes unchecked.
    fn not_understood(&self) -> Option<Error> {
        let (tk, why) = self.w.gaps.first()?;
        Some(Error {
            tk: *tk,
            msg: format!("the borrow checker does not understand this: {why}"),
            of: NONE,
        })
    }
    pub(super) fn word(&self, tk: u32) -> String {
        let t = self.g.tok(tk);
        if matches!(t.kind(), k::NTO | k::NTC | k::EOF) {
            "part of a macro".into()
        } else {
            self.g.tok_text(t)
        }
    }
    /// For `-C borrowck=show`: what is not checked, and why.
    fn report(&self, name: u32) {
        let g = self.g;
        let name = g.name(name);
        if self.w.gaps.is_empty() {
            eprintln!("borrowck: read {name}");
        }
        for (tk, why) in &self.w.gaps {
            eprintln!("borrowck: gap in {name}: {why} at token {} `{}`", g.written(*tk), self.word(*tk));
        }
    }
    fn show(&mut self, name: u32) {
        let g = self.g;
        eprintln!("trail of {}", g.name(name));
        let f = self.fx.cur;
        if let Some(f) = f {
            let s = self.fx.known_sig(f);
            eprintln!("lifetimes: {s:?}");
        }
        for (i, e) in self.fx.tl.l.iter().enumerate() {
            let place = if e.node < self.nodes.len() as u32
                && !matches!(e.k, K::Call | K::Ends | K::Closure | K::Break | K::Continue | K::May)
            {
                format!(
                    "{} ({})",
                    self.name_of(e.node),
                    if self.ty(e.node) == Ty::NONE {
                        "?".into()
                    } else {
                        g.tyname(self.ty(e.node))
                    }
                )
            } else {
                e.node.to_string()
            };
            eprintln!("{i:4} {:?} {} {place} {} at {} `{}`", e.k, e.x, e.ty, g.written(e.tk), self.word(e.tk));
        }
    }
    /// The error of `l` that is at `first`. The others are kept for the case that all are asked for.
    #[cold]
    fn keep_others(&mut self, mut l: Vec<Error>, first: u32) -> Option<Error> {
        let i = l.iter().position(|e| self.g.written(e.tk) == first)?;
        let e = l.remove(i);
        self.fx.others = l
            .into_iter()
            .map(|x| CompileError::new(self.fx.with_stars(x.tk, &x.msg), x.msg))
            .collect();
        Some(e)
    }
    /// The first error in the order of the text.
    fn check(&mut self, straight: bool) -> Option<Error> {
        let mut l: Vec<Error> = std::mem::take(&mut self.w.early)
            .into_iter()
            .map(|(tk, msg)| Error { tk, msg, of: NONE })
            .collect();
        for i in 0..self.w.done.len() {
            let gr = std::mem::take(&mut self.w.done[i]);
            self.moved(&gr, &mut l);
            self.changed(&gr, &mut l);
            self.w.done[i] = gr;
        }
        if self.g.bck >= SHOW {
            eprintln!(
                "  {}",
                if !straight {
                    "in branches"
                } else if l.is_empty() {
                    "straight"
                } else {
                    "WRONG: straight"
                }
            );
        }
        // rustc looks at all lifetimes first.
        let mut borrowed = self.borrowed();
        // What may not be changed at all is not told of a second time, at the call that it is for.
        borrowed.retain(|b| !l.iter().any(|e| self.fx.tl.begun.contains(&(e.tk, b.0))));
        l.extend(borrowed.into_iter().map(|(tk, msg)| Error { tk, msg, of: NONE }));
        l.extend(self.outlives().into_iter().map(|(tk, msg)| Error { tk, msg, of: NONE }));
        let first = l.iter().map(|e| self.g.written(e.tk)).min()?;
        self.keep_others(l, first)
    }

    // ------------------------------------------------------------ uses of what has no value
    /// Gives each place in a variable that may be moved from or begin without a value a bit: how many words they need.
    fn bits(&mut self, gr: &Graph, of: &mut Vec<u32>) -> usize {
        let mut any = false;
        for x in &gr.sts {
            if x.what != Do::Live && (x.what != Do::Move || self.nodes[x.node as usize].way & MINE == 0) {
                continue;
            }
            let r = self.nodes[x.node as usize].root as usize;
            if matches!(self.nodes[r].el, El::Var(_) | El::Value) {
                (self.nodes[r].way, any) = (self.nodes[r].way | LATE, true);
            }
        }
        if !any {
            return 0;
        }
        let mut n = 0;
        of.clear();
        of.extend(self.nodes.iter().map(|x| {
            if self.nodes[x.root as usize].way & LATE == 0 {
                return NONE;
            }
            n += 1;
            n - 1
        }));
        for x in &mut self.nodes {
            x.way &= !LATE;
        }
        (n as usize).div_ceil(64)
    }
    pub(super) fn owned(&self, n: u32) -> bool {
        self.nodes[n as usize].way & MINE != 0
    }
    /// Is that no element of an array?
    fn nothing(&self, n: u32) -> bool {
        matches!(self.nodes[n as usize].el, El::Rest(i) if { let (a, b) = self.fx.tl.ranges[i as usize]; a == b })
    }
    /// The node and all in it.
    pub(super) fn within(&self, n: u32, f: &mut impl FnMut(u32)) {
        f(n);
        let mut i = self.nodes[n as usize].child;
        while i != NONE {
            self.within(i, f);
            i = self.nodes[i as usize].next;
        }
    }
    /// What `x` does to a state: two sets of `w` words, the places that may have no value, and of those what was moved
    /// out.
    fn apply(&self, x: &St, of: &[u32], w: usize, state: &mut [u64]) {
        let (unset, moved) = match x.what {
            Do::Move if self.nothing(x.node) => return,
            Do::Move if self.owned(x.node) => (true, true),
            Do::Live => (true, false),
            Do::Let | Do::Set => (false, false),
            _ => return,
        };
        if of[x.node as usize] == NONE {
            return;
        }
        let mut mark = |i: u32| {
            let i = of[i as usize] as usize;
            for (at, on) in [(i / 64, unset), (w + i / 64, moved)] {
                if on {
                    state[at] |= 1 << (i % 64);
                } else {
                    state[at] &= !(1 << (i % 64));
                }
            }
        };
        self.within(x.node, &mut mark);
        if x.what == Do::Move && !self.fx.tl.rests.is_empty() {
            self.common(x.node, &mut mark);
        }
    }
    /// The places that have elements of an array in common with `n`, or with what `n` is in.
    #[cold]
    fn common(&self, n: u32, f: &mut impl FnMut(u32)) {
        let tl = &self.fx.tl;
        let of = |i: u32| match self.nodes[i as usize].el {
            El::At(i, _) => Some((i / 2, i / 2 + 1)),
            El::Rest(i) => Some(tl.ranges[i as usize]),
            _ => None,
        };
        let mut i = n;
        while self.nodes[i as usize].par != NONE {
            let par = self.nodes[i as usize].par;
            if let Some((a, b)) = of(i) {
                let meets = |x: u32| x != i && of(x).is_some_and(|(c, d)| a.max(c) < b.min(d));
                // One element has nothing in common with others but the ranges.
                if matches!(self.nodes[i as usize].el, El::At(..)) {
                    for &x in &tl.rests {
                        if self.nodes[x as usize].par == par && meets(x) {
                            f(x);
                        }
                    }
                } else {
                    let mut x = self.nodes[par as usize].child;
                    while x != NONE {
                        if meets(x) {
                            self.within(x, f);
                        }
                        x = self.nodes[x as usize].next;
                    }
                }
            }
            i = par;
        }
    }
    fn moved(&mut self, gr: &Graph, out: &mut Vec<Error>) {
        let mut f = std::mem::take(&mut self.w.flow);
        let mut of = std::mem::take(&mut f.of);
        let w = self.bits(gr, &mut of);
        if w != 0 {
            self.flow(
                &mut f,
                gr,
                2 * w,
                |x, now| self.apply(x, &of, w, now),
                |_, x, now| {
                    if matches!(x.what, Do::Note | Do::Dead) || of[x.node as usize] == NONE {
                        return;
                    }
                    if let Some(msg) = self.wrong(gr, x, &of, w, now) {
                        out.push(Error { tk: x.tk, msg, of: NONE });
                    }
                },
            );
        }
        f.of = of;
        self.w.flow = f;
    }
    // ------------------------------------------------------------ changes of what cannot be changed
    /// Assignments and borrows as `&mut` of what is not `mut`, or behind a `&` or `*const`.
    fn changed(&mut self, gr: &Graph, out: &mut Vec<Error>) {
        let mut bad = vec![];
        for (i, x) in gr.sts.iter().enumerate() {
            if x.clo || !matches!(x.what, Do::Set | Do::Mut) {
                continue;
            }
            let Some(why) = self.frozen(x.node) else { continue };
            // That is said where the closure is, see `capture`.
            if !gr.mv
                && !gr.behind.contains(&x.node)
                && self.nodes[why as usize].el == El::Deref
                && self.nodes[self.nodes[why as usize].root as usize].own < gr.id
            {
                continue;
            }
            bad.push((i, why));
        }
        if bad.is_empty() {
            return;
        }
        let mut f = std::mem::take(&mut self.w.flow);
        let set = self.set_before(&mut f, gr, &bad);
        self.w.flow = f;
        let from = out.len();
        for &(i, why) in &bad {
            let x = &gr.sts[i];
            let known = match set.get(&(i as u32)) {
                Some(s) => *s,
                None => false,
            };
            if !known {
                continue;
            }
            let root = self.nodes[x.node as usize].root;
            let first = out[from..].iter().any(|e: &Error| e.of == root);
            if out[from..].iter().any(|e| e.of == root && e.tk == x.tk) {
                continue;
            }
            let msg = self.why_frozen(gr, x, why);
            // Two or more borrows of the same variable are one error, where that is bound.
            if x.what == Do::Mut && why == root && first {
                if let El::Var(tk) = self.nodes[root as usize].el {
                    for e in &mut out[from..] {
                        if e.of == root {
                            e.tk = tk;
                        }
                    }
                }
                continue;
            }
            out.push(Error { tk: x.tk, msg, of: if x.what == Do::Mut && why == root { root } else { NONE } });
        }
    }
    /// Is any variable bound with `mut` for which the events alone do not tell that it has to be? They do for nearly
    /// all: the statements are only read for the others.
    fn maybe_vain_mut(&self) -> bool {
        const OPEN: u8 = 1;
        const GIVEN: u8 = 2;
        let mut how = vec![0; self.nodes.len()];
        let mut left = 0;
        for (i, x) in self.nodes.iter().enumerate() {
            if matches!(x.el, El::Var(tk) if self.g.tok(tk - 1) == kw(s::MUT)) {
                how[i] = OPEN;
                left += 1;
            }
        }
        for e in &self.fx.tl.l {
            if left == 0 {
                return false;
            }
            let changed = match e.k {
                // Any value but the one it begins with is a change.
                K::Let | K::Param | K::Bind => {
                    how[e.node as usize] |= GIVEN;
                    None
                }
                K::Mut | K::Change => self.changed_root(e.node),
                K::Set => self
                    .changed_root(e.node)
                    .filter(|root| *root != e.node || how[*root as usize] & GIVEN != 0),
                _ => None,
            };
            let Some(root) = changed.filter(|n| how[*n as usize] & OPEN != 0) else {
                continue;
            };
            // In a macro it may be one of several expansions of the same text.
            if matches!(self.nodes[root as usize].el, El::Var(tk) if tk < crate::X0) {
                how[root as usize] &= !OPEN;
                left -= 1;
            }
        }
        left != 0
    }
    /// For the lint `unused_mut`: which variables of these statements have to be `mut`.
    #[cold]
    fn note_muts(&mut self, gr: &Graph) {
        let mut l = vec![];
        for (i, x) in gr.sts.iter().enumerate() {
            if !x.clo && matches!(x.what, Do::Set | Do::Mut) {
                if let Some(root) = self.changed_root(x.node) {
                    l.push((i, root));
                }
            }
        }
        let mut f = std::mem::take(&mut self.w.flow);
        let set = self.set_before(&mut f, gr, &l);
        self.w.flow = f;
        let mut facts = self.g.lint.facts.lock().unwrap();
        // Its first value makes no variable `mut`.
        let is_first = |i: usize, root: u32| {
            gr.sts[i].what == Do::Set && gr.sts[i].node == root && set.get(&(i as u32)) == Some(&false)
        };
        // For rustc `asm!` gives none, as in `out(reg) x` or `inout(reg) y => x`.
        let by_asm = |x: &St| x.what == Do::Set && matches!(self.g.tok(x.tk - 1).kind(), k::RP | k::FATARROW);
        let given: HashSet<u32> = gr
            .sts
            .iter()
            .filter(|x| matches!(x.what, Do::Let | Do::Set) && !by_asm(x))
            .map(|x| x.node)
            .collect();
        let only_asm: HashSet<u32> = l
            .iter()
            .filter(|(i, root)| by_asm(&gr.sts[*i]) && is_first(*i, *root) && !given.contains(root))
            .map(|x| x.1)
            .collect();
        for (i, x) in self.nodes.iter().enumerate() {
            // Nothing is told of a variable that never gets a value, or not where anything comes.
            let El::Var(tk) = x.el else { continue };
            let has_value = self.g.tok(tk.max(2) - 2) != kw(s::LET) || given.contains(&(i as u32));
            if has_value && !only_asm.contains(&(i as u32)) {
                facts.checked(tk, false);
            }
        }
        for (i, root) in l {
            if let El::Var(tk) = self.nodes[root as usize].el {
                if !is_first(i, root) {
                    facts.checked(tk, true);
                }
            }
        }
    }
    /// The variable that has to be `mut` for a change of the place `n`, which is it or in it and behind no pointer.
    fn changed_root(&self, mut n: u32) -> Option<u32> {
        loop {
            let x = &self.nodes[n as usize];
            if x.par == NONE {
                return matches!(x.el, El::Var(_)).then_some(n);
            }
            let up = self.nodes[x.par as usize].ty;
            if x.el == El::Deref && up != Ty::NONE && mods(up) != 0 {
                return None;
            }
            n = x.par;
        }
    }
    /// What forbids to change the place `n`: the place itself or one around it.
    pub fn frozen(&self, mut n: u32) -> Option<u32> {
        // Behind a `&mut` it does not matter whether the variable that holds that is `mut`.
        let mut any = false;
        loop {
            let x = &self.nodes[n as usize];
            if x.par == NONE {
                let ok = match x.el {
                    El::Var(tk) => any || self.said_mut(tk),
                    El::Frozen(_) => false,
                    _ => true,
                };
                return (!ok).then_some(n);
            }
            if x.el == El::Deref {
                let up = self.nodes[x.par as usize].ty;
                if up == Ty::NONE {
                    return None;
                }
                if mods(up) != 0 {
                    match self.g.deref(up).0 {
                        REF | CPTR => return Some(n),
                        MUTREF => any = true,
                        _ => return None,
                    }
                }
            }
            n = x.par;
        }
    }
    /// Is the name at `tk` bound with `mut`? Also if that cannot be told.
    fn said_mut(&self, tk: u32) -> bool {
        let g = self.g;
        let (a, b) = (g.tok(tk - 1), g.tok(tk - 2));
        if a.kind() == k::NTO {
            return true;
        }
        // `ref mut x`, `&mut x`, `&'a mut self`
        a == kw(s::MUT) && b != kw(s::REF) && !matches!(b.kind(), k::AND | k::ANDAND | k::LIFE)
    }
    /// For each of these statements that is in a block that is reached: may its variable have been given a value
    /// before?
    fn set_before(&self, f: &mut Flows, gr: &Graph, bad: &[(usize, u32)]) -> HashMap<u32, bool> {
        // Variables without a value at first, a bit for each; the others have one.
        let roots: HashSet<u32> = bad.iter().map(|b| self.nodes[gr.sts[b.0].node as usize].root).collect();
        let mut late: HashMap<u32, usize> = HashMap::new();
        for x in &gr.sts {
            if x.what == Do::Live && roots.contains(&x.node) {
                let n = late.len();
                late.entry(x.node).or_insert(n);
            }
        }
        let bit = |n: u32| late.get(&n).copied();
        let words = late.len().div_ceil(64);
        let step = |x: &St, now: &mut [u64]| {
            if !matches!(x.what, Do::Live | Do::Let | Do::Set) {
                return;
            }
            let Some(i) = bit(x.node) else { return };
            if x.what == Do::Live {
                now[i / 64] &= !(1 << (i % 64));
            } else {
                now[i / 64] |= 1 << (i % 64);
            }
        };
        let mut r = HashMap::new();
        self.flow(f, gr, words, step, |i, x, now| {
            if x.clo || !matches!(x.what, Do::Set | Do::Mut) {
                return;
            }
            r.insert(i, bit(self.nodes[x.node as usize].root).is_none_or(|i| now[i / 64] >> (i % 64) & 1 != 0));
        });
        r
    }
    /// What the place `n`, a `*`, follows.
    pub fn behind(&self, n: u32) -> &'static str {
        if self.g.deref(self.nodes[self.nodes[n as usize].par as usize].ty).0 == REF {
            "a `&` reference"
        } else {
            "a `*const` pointer"
        }
    }
    /// Why nothing can move out of the place `n`, if that is so.
    pub fn cannot_move(&self, n: u32) -> Option<String> {
        let g = self.g;
        let (mut i, mut why) = (n, None);
        loop {
            let x = &self.nodes[i as usize];
            if x.par == NONE {
                return match x.el {
                    El::Static => Some("cannot move out of a static item".into()),
                    El::Frozen(s) => Some(format!("cannot move out of static item `{}`", g.name(s))),
                    _ => why,
                };
            }
            let up = self.nodes[x.par as usize].ty;
            // What is not known is not an error.
            if up == Ty::NONE {
                return None;
            }
            match x.el {
                El::Over => {
                    why = Some(if self.nodes[x.par as usize].el == El::Index {
                        let whole = self.nodes[self.nodes[x.par as usize].par as usize].ty;
                        if whole == Ty::NONE {
                            "cannot move out of an index".into()
                        } else {
                            format!("cannot move out of index of `{}`", g.tyname(whole))
                        }
                    } else {
                        let name = g.tyname(up);
                        match name.split('<').next() {
                            Some(count @ ("Rc" | "Arc")) => format!("cannot move out of an `{count}`"),
                            _ => format!("cannot move out of dereference of `{name}`"),
                        }
                    })
                }
                El::Deref if mods(up) != 0 => {
                    let kind = match g.deref(up).0 {
                        REF => "a shared reference",
                        MUTREF => "a mutable reference",
                        _ => "a raw pointer",
                    };
                    let named = !matches!(self.nodes[x.root as usize].el, El::Temp | El::Value);
                    why = Some(if named {
                        let name = self.in_variant(n).unwrap_or_else(|| format!("`{}`", self.name_of(n)));
                        format!("cannot move out of {name} which is behind {kind}")
                    } else {
                        format!("cannot move out of {kind}")
                    });
                }
                El::Field(_) if mods(up) == 0 && g.adt(up).is_some_and(|a| a.drop.is_some()) && !g.is_box(up) => {
                    why = Some(format!("cannot move out of type `{}`, which implements the `Drop` trait", g.tyname(up)))
                }
                El::Index | El::At(..) | El::Rest(_) | El::Tail(_) if mods(up) == 0 => match g.tys[up] {
                    Tk::Slice(_) => why = Some(format!("cannot move out of type `{}`, a non-copy slice", g.tyname(up))),
                    Tk::Array(..) if x.el == El::Index => {
                        why = Some(format!("cannot move out of type `{}`, a non-copy array", g.tyname(up)))
                    }
                    _ => {}
                },
                _ => {}
            }
            i = x.par;
        }
    }
    /// What a guard does with a variable of its arm that is only lent to it.
    pub fn in_guard(&self, what: Do, n: u32) -> Option<String> {
        if !matches!(what, Do::Move | Do::Mut | Do::Set) || !self.w.guard.contains(&self.nodes[n as usize].root) {
            return None;
        }
        let name = self.name_of(n);
        if what == Do::Move {
            return self.owned(n).then(|| format!("cannot move out of `{name}` in pattern guard"));
        }
        let mut i = n;
        while self.nodes[i as usize].par != NONE {
            let x = &self.nodes[i as usize];
            let up = self.nodes[x.par as usize].ty;
            // Behind another reference it has nothing to do with the guard.
            if x.el == El::Deref && (up == Ty::NONE || mods(up) != 0 && self.g.deref(up).0 != MUTREF) {
                return None;
            }
            i = x.par;
        }
        Some(if what == Do::Set {
            format!("cannot assign to `{name}`, as it is immutable for the pattern guard")
        } else {
            format!("cannot borrow `{name}` as mutable, as it is immutable for the pattern guard")
        })
    }
    fn why_frozen(&self, gr: &Graph, x: &St, why: u32) -> String {
        let name = self.name_of(x.node);
        let root = &self.nodes[self.nodes[x.node as usize].root as usize];
        let own = root.own >= gr.id;
        if x.what == Do::Set
            && why == x.node
            && self.nodes[why as usize].par == NONE
            && own
            && matches!(root.el, El::Var(_))
        {
            let bound = gr.sts.iter().any(|y| y.node == x.node && matches!(y.what, Do::Let | Do::Live));
            return if bound {
                format!("cannot assign twice to immutable variable `{name}`")
            } else {
                format!("cannot assign to immutable argument `{name}`")
            };
        }
        let (start, end) = if x.what == Do::Set {
            ("assign to", "")
        } else {
            ("borrow", " as mutable")
        };
        let by = &self.nodes[why as usize];
        let reason = match by.el {
            El::Frozen(_) if why == x.node => return format!("cannot {start} immutable static item `{name}`{end}"),
            El::Frozen(s) => format!(", as `{}` is an immutable static item", self.g.name(s)),
            El::Var(_) if why == x.node => ", as it is not declared as mutable".into(),
            El::Var(_) => format!(", as `{}` is not declared as mutable", self.name_of(why)),
            _ => {
                format!(
                    ", {} {}",
                    if x.what == Do::Set {
                        "which is behind"
                    } else {
                        "as it is behind"
                    },
                    self.behind(why)
                )
            }
        };
        format!("cannot {start} `{name}`{end}{reason}")
    }
    /// Goes through the blocks until nothing changes: `step` is what a statement does to the state, sets of `w` words
    /// that only grow where ways meet. Then `see` gets each statement that is reached, with its number and the state
    /// before it.
    fn flow(
        &self,
        f: &mut Flows,
        gr: &Graph,
        w: usize,
        step: impl Fn(&St, &mut [u64]),
        see: impl FnMut(u32, &St, &[u64]),
    ) {
        self.flow_from(f, gr, w, &[], step, see)
    }
    /// The same with a state to begin with.
    pub(super) fn flow_from(
        &self,
        f: &mut Flows,
        gr: &Graph,
        w: usize,
        start: &[u64],
        step: impl Fn(&St, &mut [u64]),
        mut see: impl FnMut(u32, &St, &[u64]),
    ) {
        let n = gr.blocks.len();
        ways(f, gr);
        let Flows { first, next, states, seen, todo, now, .. } = f;
        for (l, x) in [(&mut *seen, false), (&mut *todo, false)] {
            l.clear();
            l.resize(n, x);
        }
        for (l, m) in [(&mut *states, n * w), (&mut *now, w)] {
            l.clear();
            l.resize(m, 0);
        }
        (seen[0], todo[0]) = (true, true);
        states[..start.len()].copy_from_slice(start);
        // Blocks are numbered about as they come after another: only loops need another round.
        let mut on = true;
        while std::mem::take(&mut on) {
            for i in 0..n {
                if !std::mem::take(&mut todo[i]) {
                    continue;
                }
                now.copy_from_slice(&states[i * w..(i + 1) * w]);
                for x in self.of_block(gr, i) {
                    step(x, now);
                }
                for &j in &next[first[i] as usize..first[i + 1] as usize] {
                    let j = j as usize;
                    let mut more = !std::mem::replace(&mut seen[j], true);
                    for (s, v) in states[j * w..(j + 1) * w].iter_mut().zip(&*now) {
                        more |= *v & !*s != 0;
                        *s |= v;
                    }
                    todo[j] |= more;
                    on |= more && j <= i;
                }
            }
        }
        for i in 0..n {
            if !seen[i] {
                continue;
            }
            now.copy_from_slice(&states[i * w..(i + 1) * w]);
            for (j, x) in self.of_block(gr, i).iter().enumerate() {
                see(gr.blocks[i].start + j as u32, x, now);
                step(x, now);
            }
        }
    }
    pub(super) fn of_block<'a>(&self, gr: &'a Graph, i: usize) -> &'a [St] {
        let b = gr.blocks[i];
        &gr.sts[b.start as usize..(b.end.max(b.start) as usize).min(gr.sts.len())]
    }
    /// What is wrong with a statement before which the state is `now`.
    fn wrong(&self, gr: &Graph, x: &St, of: &[u32], w: usize, now: &[u64]) -> Option<String> {
        let has = |i: u32, at: usize| {
            let i = of[i as usize] as usize;
            now[at + i / 64] >> (i % 64) & 1 != 0
        };
        if matches!(x.what, Do::Let | Do::Live) {
            return None;
        }
        if x.what == Do::Set {
            return self.set_wrong(x, of, w, now);
        }
        let (mut part, mut moved) = (false, false);
        self.within(x.node, &mut |i| {
            part |= has(i, 0);
            moved |= has(i, w);
        });
        if !part {
            return None;
        }
        let name = self.name_of(x.node);
        let whole = has(x.node, 0);
        let how = match x.what {
            Do::Ref | Do::Mut => "borrow",
            _ => "use",
        };
        if moved {
            let node = &self.nodes[x.node as usize];
            if matches!(node.el, El::Rest(_) | El::Tail(_)) {
                return Some(format!("{how} of partially moved value: `{}`", self.name_of(node.par)));
            }
            let text = format!("{how} of {}moved value", if whole { "" } else { "partially " });
            return Some(if self.nodes[x.node as usize].el == El::Value {
                text
            } else {
                format!("{text}: `{name}`")
            });
        }
        let of_root = self.nodes[x.node as usize].root;
        let root = self.name_of(of_root);
        // One in the same statement comes later.
        let before = |st: &St| {
            let ends = |q: u32| matches!(self.g.tok(q).kind(), k::SEMI | k::LC | k::RC);
            st.tk < x.tk && (st.tk..x.tk).any(ends)
        };
        let set = |st: &St| st.what == Do::Set && self.nodes[st.node as usize].root == of_root && before(st);
        Some(if whole && gr.sts.iter().any(set) {
            format!("used binding `{root}` is possibly-uninitialized")
        } else if whole {
            format!("used binding `{root}` isn't initialized")
        } else {
            format!("partially assigned binding `{root}` isn't fully initialized")
        })
    }
    /// An assignment needs what is around the place, not the place itself.
    fn set_wrong(&self, x: &St, of: &[u32], w: usize, now: &[u64]) -> Option<String> {
        let has = |i: u32, at: usize| {
            let i = of[i as usize] as usize;
            now[at + i / 64] >> (i % 64) & 1 != 0
        };
        let mut n = x.node;
        while self.nodes[n as usize].par != NONE {
            let el = self.nodes[n as usize].el;
            n = self.nodes[n as usize].par;
            let (unset, moved) = (has(n, 0), has(n, w));
            if unset && el != El::Over {
                if moved {
                    return Some(format!(
                        "{} moved value: `{}`",
                        if matches!(el, El::Field(_)) {
                            "assign to part of"
                        } else {
                            "use of"
                        },
                        self.name_of(n)
                    ));
                }
                let root = self.name_of(self.nodes[n as usize].root);
                return Some(if !matches!(el, El::Field(_)) {
                    format!("used binding `{root}` isn't initialized")
                } else {
                    format!("partially assigned binding `{root}` isn't fully initialized")
                });
            }
            if el == El::Deref {
                return None;
            }
        }
        None
    }
    /// Place `n`, if it is a field of an enum's variant: that variant.
    fn in_variant(&self, n: u32) -> Option<String> {
        let g = self.g;
        let x = &self.nodes[n as usize];
        let El::Field(field) = x.el else { return None };
        let up = self.nodes[x.par as usize].ty;
        let adt = g.adt(up).filter(|a| field & PART == 0 && mods(up) == 0 && a.is_enum())?;
        let variant = (0..adt.nvariants)
            .map(|i| &g.variants[(adt.variants + i) as usize])
            .find(|v| (v.fields..v.fields + v.nfields).contains(&field))?;
        let whole = self.name_of(x.par);
        Some(format!("`{}` as enum variant `{}`", whole.trim_start_matches('*'), g.name(variant.name)))
    }
    pub fn name_of(&self, n: u32) -> String {
        let x = &self.nodes[n as usize];
        let g = self.g;
        let up = || self.name_of(x.par);
        match x.el {
            El::Var(tk) => g.tok_text(g.tok(tk)),
            El::Static | El::Temp | El::Value => "value".into(),
            El::Frozen(name) => g.name(name).into(),
            El::Deref => format!("*{}", up()),
            El::Over => up(),
            // `a.b` where `*a` has the field
            El::Field(_) | El::Index | El::At(..) | El::Rest(_) | El::Tail(_)
                if self.nodes[x.par as usize].el == El::Deref
                    && self.nodes[self.nodes[x.par as usize].par as usize].el != El::Temp =>
            {
                let whole = self.piece(x);
                format!("{}{whole}", self.name_of(self.nodes[x.par as usize].par))
            }
            El::Field(_) | El::Index | El::At(..) | El::Rest(_) | El::Tail(_) => format!("{}{}", up(), self.piece(x)),
        }
    }
    /// How one element is written behind what it is in.
    fn piece(&self, x: &Place) -> String {
        let g = self.g;
        match x.el {
            El::Field(f) if f & PART != 0 => format!(".{}", f & !PART),
            El::Field(f) => {
                let name = g.fields[f as usize].name;
                if self.nodes[x.par as usize].ty != Ty::NONE && name != 0 {
                    format!(".{}", g.name(name))
                } else {
                    ".0".into()
                }
            }
            _ => "[..]".into(),
        }
    }
}
/// Fills in where the blocks of `gr` go on.
fn ways(f: &mut Flows, gr: &Graph) {
    let n = gr.blocks.len();
    f.first.clear();
    f.first.resize(n + 1, 0);
    for e in &gr.edges {
        f.first[e.0 as usize] += 1;
    }
    let mut sum = 0;
    for x in &mut f.first {
        sum += *x;
        *x = sum;
    }
    // From the ends of the parts to their beginnings.
    f.next.clear();
    f.next.resize(gr.edges.len(), 0);
    for e in gr.edges.iter().rev() {
        let at = &mut f.first[e.0 as usize];
        *at -= 1;
        f.next[*at as usize] = e.1;
    }
}
