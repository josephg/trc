//! The checks of the borrow checker on the graph that `reread.rs` makes: so far that nothing is used that was moved or never set. The rules
//! are those of `rustc_borrowck` 1.100 (`check_if_path_or_subpath_is_moved` and its neighbours). See docs/research/borrowck.md.
use super::{reread::*, *};
use std::collections::HashMap;

/// How `G::bck` says what to do.
pub const CHECK: u8 = 1;
/// Also print what is not understood.
pub const SHOW: u8 = 2;

/// Places with a bit each: those in variables that may be moved from or begin without a value.
struct Bits {
    /// Per node, its bit or `NONE`.
    of: Vec<u32>,
    /// Words of a set. A state is two sets: what may have no value, and of that what was moved out.
    n: usize,
}
struct Error {
    tk: u32,
    msg: String,
    /// The variable that is borrowed as `&mut` though it is not `mut`, or `NONE`.
    of: u32,
    /// Without a move out of this place it is no error, or `NONE`.
    from: u32,
}

impl Fx<'_> {
    /// Is the body of `f` one to be checked? Then the main pass takes notes.
    pub(super) fn to_check(&self, f: usize) -> bool {
        let g = self.g;
        let fun = &g.fns[f];
        g.bck != 0 && f >= g.base.fns as usize && !fun.derived() && fun.body != 0 && !self.thunk && !self.wide && !self.cread && !g.in_lib(fun.module)
    }
    /// Reads the body of `f` again, for which there are notes, and checks it.
    #[cold]
    #[inline(never)]
    pub(super) fn check_body(&mut self, f: usize) {
        let (body, name) = (self.g.fns[f].body, self.g.fns[f].name);
        self.check_at(name, |r| r.body(body).is_ok());
    }
    /// The value of const or static `c` starts at the cursor.
    #[cold]
    #[inline(never)]
    pub fn note_const(&mut self, c: usize) {
        let g = self.g;
        // One number needs no look.
        let plain = matches!(g.tok(self.p) & 63, k::INT..=k::BSTR) && g.tok(self.p + 1) == k::SEMI;
        self.bk.clear();
        self.bk.on = !plain && c >= g.base.consts as usize && !g.in_lib(g.consts[c].module);
        self.bk.start = self.p;
    }
    /// Checks the value of `c`, for which there are notes.
    #[cold]
    #[inline(never)]
    pub fn check_value(&mut self, c: usize) {
        let (start, name) = (self.bk.start, self.g.consts[c].name);
        self.check_at(name, |r| r.value(start).is_ok());
    }
    fn check_at(&mut self, name: u32, read: impl FnOnce(&mut Reader) -> bool) {
        self.bk.on = false;
        let at = self.p;
        let mut r = Reader::new(self);
        let ok = read(&mut r);
        let error = if ok { r.check() } else { None };
        if r.fx.g.bck == SHOW { r.report(name, ok); }
        r.end();
        self.p = at;
        if let Some(e) = error { fail(e.tk, e.msg); }
    }
}

impl Reader<'_, '_> {
    fn word(&self, tk: u32) -> String {
        let t = self.fx.g.tok(tk);
        if matches!(t & 63, k::NTO | k::NTC | k::EOF) { "part of a macro".into() } else { self.fx.g.tok_text(t) }
    }
    /// For `-C borrowck=show`: what is not checked, and why.
    fn report(&self, name: u32, ok: bool) {
        let g = self.fx.g;
        let name = g.name(name);
        if !ok { eprintln!("borrowck: skipped {name}: {} at token {} `{}`", self.why.1, g.written(self.why.0), self.word(self.why.0)); } else { eprintln!("borrowck: read {name}"); }
        for (tk, why) in &self.gaps { eprintln!("borrowck: gap in {name}: {why} at token {} `{}`", g.written(*tk), self.word(*tk)); }
    }
    /// The first error in the order of the text.
    fn check(&mut self) -> Option<Error> {
        let graphs = std::mem::take(&mut self.done);
        let mut l: Vec<Error> = std::mem::take(&mut self.early).into_iter().map(|(tk, msg, from)| Error { tk, msg, of: NONE, from }).collect();
        for gr in &graphs {
            self.moved(gr, &mut l);
            self.changed(gr, &mut l);
        }
        if l.is_empty() || self.odd { return None; }
        // What the main pass did not see is a mistake of this one: then nothing is said about the body.
        if l.iter().any(|e| e.from != NONE && !self.witness(&graphs, e.from)) {
            self.differs("a move that the main pass did not see");
            return None;
        }
        l.into_iter().min_by_key(|e| self.fx.g.written(e.tk))
    }
    /// Did the main pass see a move out of `n` or, if that is a variable, out of a place in it?
    fn witness(&self, graphs: &[Graph], n: u32) -> bool {
        if self.nodes[n as usize].par != NONE || !matches!(self.nodes[n as usize].el, El::Var(_) | El::Value) { return self.taken(n); }
        graphs.iter().flat_map(|gr| &gr.sts).any(|x| x.what == Do::Move && self.nodes[x.node as usize].root == n && (x.clo || self.taken(x.node)))
    }

    // ------------------------------------------------------------ uses of what has no value
    fn bits(&self, gr: &Graph) -> Option<Bits> {
        let mut roots = vec![false; self.nodes.len()];
        for x in &gr.sts {
            let r = self.nodes[x.node as usize].root as usize;
            if matches!(self.nodes[r].el, El::Var(_) | El::Value) && (x.what == Do::Live || x.what == Do::Move && self.owned(x.node)) { roots[r] = true; }
        }
        let mut of = vec![NONE; self.nodes.len()];
        let mut n = 0;
        for (i, x) in self.nodes.iter().enumerate() { if roots[x.root as usize] { (of[i], n) = (n, n + 1); } }
        (n != 0).then_some(Bits { of, n: (n as usize).div_ceil(64) })
    }
    /// Is this place in the variable itself, so that it can be moved out of it? Out of others it is another error.
    fn owned(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            let x = &self.nodes[n as usize];
            let up = self.nodes[x.par as usize].ty;
            let ok = match x.el {
                El::Deref => up != NONE && mods(up) == 0,
                El::Field(_) => up == NONE || mods(up) != 0 || self.fx.g.adt(up).is_none_or(|a| a.drop == 0),
                El::At(_) => up != NONE && mods(up) == 0 && matches!(self.fx.g.tys[up as usize], Tk::Array(..)),
                _ => false,
            };
            if !ok { return false; }
            n = x.par;
        }
        true
    }
    /// The node and all in it.
    fn within(&self, n: u32, f: &mut impl FnMut(u32)) {
        f(n);
        let mut i = self.nodes[n as usize].child;
        while i != NONE {
            self.within(i, f);
            i = self.nodes[i as usize].next;
        }
    }
    fn apply(&self, x: &St, b: &Bits, state: &mut [u64]) {
        if b.of[x.node as usize] == NONE { return; }
        let (unset, moved) = match x.what {
            Do::Move if self.owned(x.node) => (true, true),
            Do::Live => (true, false),
            Do::Let | Do::Set => (false, false),
            _ => return,
        };
        self.within(x.node, &mut |i| {
            let i = b.of[i as usize] as usize;
            for (at, on) in [(i / 64, unset), (b.n + i / 64, moved)] { if on { state[at] |= 1 << (i % 64); } else { state[at] &= !(1 << (i % 64)); } }
        });
    }
    fn moved(&self, gr: &Graph, out: &mut Vec<Error>) {
        let Some(b) = self.bits(gr) else { return };
        self.flow(gr, 2 * b.n, |x, now| self.apply(x, &b, now), |_, x, now| {
            if b.of[x.node as usize] == NONE { return; }
            if let Some((msg, moved)) = self.wrong(x, &b, now) { out.push(Error { tk: x.tk, msg, of: NONE, from: if moved { self.nodes[x.node as usize].root } else { NONE } }); }
        });
    }
    // ------------------------------------------------------------ changes of what cannot be changed
    /// Assignments and borrows as `&mut` of what is not `mut`, or behind a `&` or `*const`.
    fn changed(&self, gr: &Graph, out: &mut Vec<Error>) {
        let mut bad = vec![];
        for (i, x) in gr.sts.iter().enumerate() {
            if x.clo || !matches!(x.what, Do::Set | Do::Mut) { continue; }
            let Some(why) = self.frozen(x.node) else { continue };
            // That is said where the closure is, see `capture`.
            if !gr.mv && self.nodes[why as usize].el == El::Deref && self.nodes[self.nodes[why as usize].root as usize].own < gr.id { continue; }
            bad.push((i, why));
        }
        if bad.is_empty() { return; }
        let set = self.set_before(gr, &bad);
        let from = out.len();
        for &(i, why) in &bad {
            let x = &gr.sts[i];
            let known = match set.get(&(i as u32)) { Some(s) => *s, None => false };
            if !known { continue; }
            let root = self.nodes[x.node as usize].root;
            let first = out[from..].iter().any(|e: &Error| e.of == root);
            if out[from..].iter().any(|e| e.of == root && e.tk == x.tk) { continue; }
            let msg = self.why_frozen(gr, x, why);
            // Two or more borrows of the same variable are one error, where that is bound.
            if x.what == Do::Mut && why == root && first {
                if let El::Var(tk) = self.nodes[root as usize].el { for e in &mut out[from..] { if e.of == root { e.tk = tk; } } }
                continue;
            }
            out.push(Error { tk: x.tk, msg, of: if x.what == Do::Mut && why == root { root } else { NONE }, from: NONE });
        }
    }
    /// What forbids to change the place `n`: the place itself or one around it.
    pub fn frozen(&self, mut n: u32) -> Option<u32> {
        // Behind a `&mut` it does not matter whether the variable that holds that is `mut`.
        let mut any = false;
        loop {
            let x = &self.nodes[n as usize];
            if x.par == NONE {
                let ok = match x.el { El::Var(tk) => any || self.said_mut(tk), El::Frozen(_) => false, _ => true };
                return (!ok).then_some(n);
            }
            if x.el == El::Deref {
                let up = self.nodes[x.par as usize].ty;
                if up == NONE { return None; }
                if mods(up) != 0 {
                    match self.fx.g.deref(up).0 {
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
        let g = self.fx.g;
        let (a, b) = (g.tok(tk - 1), g.tok(tk - 2));
        if a & 63 == k::NTO { return true; }
        // `ref mut x`, `&mut x`, `&'a mut self`
        a == kw(s::MUT) && b != kw(s::REF) && !matches!(b & 63, k::AND | k::ANDAND | k::LIFE)
    }
    /// For each of these statements that is in a block that is reached: may its variable have been given a value before?
    fn set_before(&self, gr: &Graph, bad: &[(usize, u32)]) -> HashMap<u32, bool> {
        // Variables without a value at first, a bit for each; the others have one.
        let mut late: Vec<u32> = vec![];
        for x in &gr.sts { if x.what == Do::Live && bad.iter().any(|b| self.nodes[gr.sts[b.0].node as usize].root == x.node) && !late.contains(&x.node) { late.push(x.node); } }
        let bit = |n: u32| late.iter().position(|x| *x == n);
        let words = late.len().div_ceil(64);
        let step = |x: &St, now: &mut [u64]| {
            if !matches!(x.what, Do::Live | Do::Let | Do::Set) { return; }
            let Some(i) = bit(x.node) else { return };
            if x.what == Do::Live { now[i / 64] &= !(1 << (i % 64)); } else { now[i / 64] |= 1 << (i % 64); }
        };
        let mut r = HashMap::new();
        self.flow(gr, words, step, |i, x, now| {
            if x.clo || !matches!(x.what, Do::Set | Do::Mut) { return; }
            r.insert(i, bit(self.nodes[x.node as usize].root).is_none_or(|i| now[i / 64] >> (i % 64) & 1 != 0));
        });
        r
    }
    /// What the place `n`, a `*`, follows.
    pub fn behind(&self, n: u32) -> &'static str { if self.fx.g.deref(self.nodes[self.nodes[n as usize].par as usize].ty).0 == REF { "a `&` reference" } else { "a `*const` pointer" } }
    /// Why nothing can move out of the place `n`, if that is so.
    pub fn cannot_move(&self, n: u32) -> Option<String> {
        let g = self.fx.g;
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
            if up == NONE { return None; }
            match x.el {
                El::Over => why = Some(if self.nodes[x.par as usize].el == El::Index { "cannot move out of an index".into() } else { format!("cannot move out of dereference of `{}`", g.tyname(up)) }),
                El::Deref if mods(up) != 0 => {
                    let kind = match g.deref(up).0 { REF => "a shared reference", MUTREF => "a mutable reference", _ => "a raw pointer" };
                    let named = !matches!(self.nodes[x.root as usize].el, El::Temp | El::Value);
                    why = Some(if named { format!("cannot move out of `{}` which is behind {kind}", self.name_of(n)) } else { format!("cannot move out of {kind}") });
                }
                El::Field(_) if mods(up) == 0 && g.adt(up).is_some_and(|a| a.drop != 0) && !g.is_box(up) => why = Some(format!("cannot move out of type `{}`, which implements the `Drop` trait", g.tyname(up))),
                El::Index | El::At(_) if mods(up) == 0 => match g.tys[up as usize] {
                    Tk::Slice(_) => why = Some(format!("cannot move out of type `{}`, a non-copy slice", g.tyname(up))),
                    Tk::Array(..) if x.el == El::Index => why = Some(format!("cannot move out of type `{}`, a non-copy array", g.tyname(up))),
                    _ => {}
                },
                _ => {}
            }
            i = x.par;
        }
    }
    /// What a guard does with a variable of its arm that is only lent to it.
    pub fn in_guard(&self, what: Do, n: u32) -> Option<String> {
        if !matches!(what, Do::Move | Do::Mut | Do::Set) || !self.guard.contains(&self.nodes[n as usize].root) { return None; }
        let name = self.name_of(n);
        if what == Do::Move { return self.owned(n).then(|| format!("cannot move out of `{name}` in pattern guard")); }
        let mut i = n;
        while self.nodes[i as usize].par != NONE {
            let x = &self.nodes[i as usize];
            let up = self.nodes[x.par as usize].ty;
            // Behind another reference it has nothing to do with the guard.
            if x.el == El::Deref && (up == NONE || mods(up) != 0 && self.fx.g.deref(up).0 != MUTREF) { return None; }
            i = x.par;
        }
        Some(if what == Do::Set { format!("cannot assign to `{name}`, as it is immutable for the pattern guard") } else { format!("cannot borrow `{name}` as mutable, as it is immutable for the pattern guard") })
    }
    fn why_frozen(&self, gr: &Graph, x: &St, why: u32) -> String {
        let name = self.name_of(x.node);
        let root = &self.nodes[self.nodes[x.node as usize].root as usize];
        let own = root.own >= gr.id;
        if x.what == Do::Set && why == x.node && self.nodes[why as usize].par == NONE && own && matches!(root.el, El::Var(_)) {
            let bound = gr.sts.iter().any(|y| y.node == x.node && matches!(y.what, Do::Let | Do::Live));
            return if bound { format!("cannot assign twice to immutable variable `{name}`") } else { format!("cannot assign to immutable argument `{name}`") };
        }
        let (start, end) = if x.what == Do::Set { ("assign to", "") } else { ("borrow", " as mutable") };
        let by = &self.nodes[why as usize];
        let reason = match by.el {
            El::Frozen(_) if why == x.node => return format!("cannot {start} immutable static item `{name}`{end}"),
            El::Frozen(s) => format!(", as `{}` is an immutable static item", self.fx.g.name(s)),
            El::Var(_) if why == x.node => ", as it is not declared as mutable".into(),
            El::Var(_) => format!(", as `{}` is not declared as mutable", self.name_of(why)),
            _ => {
                format!(", {} {}", if x.what == Do::Set { "which is behind" } else { "as it is behind" }, self.behind(why))
            }
        };
        format!("cannot {start} `{name}`{end}{reason}")
    }
    /// Goes through the blocks until nothing changes: `step` is what a statement does to the state, sets of `w` words that only grow where ways
    /// meet. Then `see` gets each statement that is reached, with its number and the state before it.
    fn flow(&self, gr: &Graph, w: usize, step: impl Fn(&St, &mut [u64]), mut see: impl FnMut(u32, &St, &[u64])) {
        let n = gr.blocks.len();
        let mut next: Vec<Vec<u32>> = vec![vec![]; n];
        for e in &gr.edges { next[e.0 as usize].push(e.1); }
        let mut states = vec![0u64; n * w];
        let mut seen = vec![false; n];
        let mut work = std::collections::BTreeSet::from([0u32]);
        seen[0] = true;
        let mut now = vec![0u64; w];
        while let Some(i) = work.pop_first() {
            let i = i as usize;
            now.copy_from_slice(&states[i * w..(i + 1) * w]);
            for x in self.of_block(gr, i) { step(x, &mut now); }
            for &j in &next[i] {
                let at = j as usize * w;
                let mut more = !std::mem::replace(&mut seen[j as usize], true);
                for (s, v) in states[at..at + w].iter_mut().zip(&now) {
                    more |= *v & !*s != 0;
                    *s |= v;
                }
                if more { work.insert(j); }
            }
        }
        for i in 0..n {
            if !seen[i] { continue; }
            now.copy_from_slice(&states[i * w..(i + 1) * w]);
            for (j, x) in self.of_block(gr, i).iter().enumerate() {
                see(gr.blocks[i].start + j as u32, x, &now);
                step(x, &mut now);
            }
        }
    }
    fn of_block<'a>(&self, gr: &'a Graph, i: usize) -> &'a [St] {
        let b = gr.blocks[i];
        &gr.sts[b.start as usize..(b.end.max(b.start) as usize).min(gr.sts.len())]
    }
    /// What is wrong with a statement before which the state is `now`.
    fn wrong(&self, x: &St, b: &Bits, now: &[u64]) -> Option<(String, bool)> {
        let has = |i: u32, at: usize| { let i = b.of[i as usize] as usize; now[at + i / 64] >> (i % 64) & 1 != 0 };
        if matches!(x.what, Do::Let | Do::Live) { return None; }
        if x.what == Do::Set { return self.set_wrong(x, b, now).map(|m| (m, false)); }
        let (mut part, mut moved) = (false, false);
        self.within(x.node, &mut |i| {
            part |= has(i, 0);
            moved |= has(i, b.n);
        });
        if !part { return None; }
        let name = self.name_of(x.node);
        let whole = has(x.node, 0);
        let how = match x.what { Do::Ref | Do::Mut => "borrow", _ => "use" };
        if moved {
            let text = format!("{how} of {}moved value", if whole { "" } else { "partially " });
            return Some((if self.nodes[x.node as usize].el == El::Value { text } else { format!("{text}: `{name}`") }, true));
        }
        let root = self.name_of(self.nodes[x.node as usize].root);
        Some((if whole { format!("used binding `{root}` isn't initialized") } else { format!("partially assigned binding `{root}` isn't fully initialized") }, false))
    }
    /// An assignment needs what is around the place, not the place itself.
    fn set_wrong(&self, x: &St, b: &Bits, now: &[u64]) -> Option<String> {
        let has = |i: u32, at: usize| { let i = b.of[i as usize] as usize; now[at + i / 64] >> (i % 64) & 1 != 0 };
        let mut n = x.node;
        while self.nodes[n as usize].par != NONE {
            let el = self.nodes[n as usize].el;
            n = self.nodes[n as usize].par;
            let (unset, moved) = (has(n, 0), has(n, b.n));
            if unset && el != El::Over {
                if moved { return Some(format!("{} moved value: `{}`", if matches!(el, El::Field(_)) { "assign to part of" } else { "use of" }, self.name_of(n))); }
                let root = self.name_of(self.nodes[n as usize].root);
                return Some(if !matches!(el, El::Field(_)) { format!("used binding `{root}` isn't initialized") } else { format!("partially assigned binding `{root}` isn't fully initialized") });
            }
            if el == El::Deref { return None; }
        }
        None
    }
    pub fn name_of(&self, n: u32) -> String {
        let x = &self.nodes[n as usize];
        let g = self.fx.g;
        let up = || self.name_of(x.par);
        match x.el {
            El::Var(tk) => g.tok_text(g.tok(tk)),
            El::Static | El::Temp | El::Value => "value".into(),
            El::Frozen(name) => g.name(name).into(),
            El::Deref => format!("*{}", up()),
            El::Over => up(),
            // `a.b` where `*a` has the field
            El::Field(_) | El::Index | El::At(_) if self.nodes[x.par as usize].el == El::Deref && self.nodes[self.nodes[x.par as usize].par as usize].el != El::Temp => {
                let whole = self.piece(x);
                format!("{}{whole}", self.name_of(self.nodes[x.par as usize].par))
            }
            El::Field(_) | El::Index | El::At(_) => format!("{}{}", up(), self.piece(x)),
        }
    }
    /// How one element is written behind what it is in.
    fn piece(&self, x: &reread::Node) -> String {
        let g = self.fx.g;
        match x.el {
            El::Field(f) if f & PART_ != 0 => format!(".{}", f & !PART_),
            El::Field(f) => {
                let name = g.fields[f as usize].name;
                if self.nodes[x.par as usize].ty != NONE && name != 0 { format!(".{}", g.name(name)) } else { ".0".into() }
            }
            _ => "[..]".into(),
        }
    }
}
const PART_: u32 = jot::PART;
