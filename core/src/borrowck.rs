//! The checks of the borrow checker on the graph that `reread.rs` makes: so far that nothing is used that was moved or never set. The rules
//! are those of `rustc_borrowck` 1.100 (`check_if_path_or_subpath_is_moved` and its neighbours). See docs/research/borrowck.md.
use super::{reread::*, *};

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
        self.bk.on = false;
        let (body, at) = (self.g.fns[f].body, self.p);
        let mut r = Reader::new(self);
        let ok = r.body(body).is_ok();
        let show = r.fx.g.bck == SHOW;
        if show { r.report(f, ok); }
        let error = if ok { r.check() } else { None };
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
    fn report(&self, f: usize, ok: bool) {
        let g = self.fx.g;
        let name = g.name(g.fns[f].name);
        if !ok { eprintln!("borrowck: skipped {name}: {} at token {} `{}`", self.why.1, g.written(self.why.0), self.word(self.why.0)); } else { eprintln!("borrowck: read {name}"); }
        for (tk, why) in &self.gaps { eprintln!("borrowck: gap in {name}: {why} at token {} `{}`", g.written(*tk), self.word(*tk)); }
    }
    /// The first error in the order of the text.
    fn check(&mut self) -> Option<Error> {
        let graphs = std::mem::take(&mut self.done);
        let mut l: Vec<Error> = vec![];
        for gr in &graphs { self.moved(gr, &mut l); }
        l.into_iter().min_by_key(|e| self.fx.g.written(e.tk))
    }

    // ------------------------------------------------------------ uses of what has no value
    fn bits(&self, gr: &Graph) -> Option<Bits> {
        let mut roots = vec![false; self.nodes.len()];
        for x in &gr.sts {
            let r = self.nodes[x.node as usize].root as usize;
            if matches!(self.nodes[r].el, El::Var(_)) && (x.what == Do::Live || x.what == Do::Move && self.owned(x.node)) { roots[r] = true; }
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
        let (n, w) = (gr.blocks.len(), 2 * b.n);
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
            for x in self.of_block(gr, i) { self.apply(x, &b, &mut now); }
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
            for x in self.of_block(gr, i) {
                if b.of[x.node as usize] != NONE { if let Some(msg) = self.wrong(x, &b, &now) { out.push(Error { tk: x.tk, msg }); } }
                self.apply(x, &b, &mut now);
            }
        }
    }
    fn of_block<'a>(&self, gr: &'a Graph, i: usize) -> &'a [St] {
        let b = gr.blocks[i];
        &gr.sts[b.start as usize..(b.end.max(b.start) as usize).min(gr.sts.len())]
    }
    /// What is wrong with a statement before which the state is `now`.
    fn wrong(&self, x: &St, b: &Bits, now: &[u64]) -> Option<String> {
        let has = |i: u32, at: usize| { let i = b.of[i as usize] as usize; now[at + i / 64] >> (i % 64) & 1 != 0 };
        if matches!(x.what, Do::Let | Do::Live) { return None; }
        if x.what == Do::Set { return self.set_wrong(x, b, now); }
        let (mut part, mut moved) = (false, false);
        self.within(x.node, &mut |i| {
            part |= has(i, 0);
            moved |= has(i, b.n);
        });
        if !part { return None; }
        let name = self.name_of(x.node);
        let whole = has(x.node, 0);
        let how = match x.what { Do::Ref | Do::Mut => "borrow", _ => "use" };
        if moved { return Some(format!("{how} of {}moved value: `{name}`", if whole { "" } else { "partially " })); }
        let root = self.name_of(self.nodes[x.node as usize].root);
        Some(if whole { format!("used binding `{root}` isn't initialized") } else { format!("partially assigned binding `{root}` isn't fully initialized") })
    }
    /// An assignment needs what is around the place, not the place itself.
    fn set_wrong(&self, x: &St, b: &Bits, now: &[u64]) -> Option<String> {
        let has = |i: u32, at: usize| { let i = b.of[i as usize] as usize; now[at + i / 64] >> (i % 64) & 1 != 0 };
        let mut n = x.node;
        while self.nodes[n as usize].par != NONE {
            let el = self.nodes[n as usize].el;
            n = self.nodes[n as usize].par;
            let (unset, moved) = (has(n, 0), has(n, b.n));
            if unset && matches!(el, El::Deref | El::Field(_)) {
                if moved { return Some(format!("{} moved value: `{}`", if el == El::Deref { "use of" } else { "assign to part of" }, self.name_of(n))); }
                let root = self.name_of(self.nodes[n as usize].root);
                return Some(if el == El::Deref { format!("used binding `{root}` isn't initialized") } else { format!("partially assigned binding `{root}` isn't fully initialized") });
            }
            if el == El::Deref { return None; }
        }
        None
    }
    fn name_of(&self, n: u32) -> String {
        let x = &self.nodes[n as usize];
        let g = self.fx.g;
        let up = || self.name_of(x.par);
        match x.el {
            El::Var(tk) => g.tok_text(g.tok(tk)),
            El::Static | El::Temp => "value".into(),
            El::Deref => format!("*{}", up()),
            El::Over => up(),
            El::Field(f) if f & PART_ != 0 => format!("{}.{}", up(), f & !PART_),
            El::Field(f) => {
                let name = g.fields[f as usize].name;
                if self.nodes[x.par as usize].ty != NONE && name != 0 { format!("{}.{}", up(), g.name(name)) } else { format!("{}.0", up()) }
            }
            El::Index | El::At(_) => format!("{}[..]", up()),
        }
    }
}
const PART_: u32 = jot::PART;
