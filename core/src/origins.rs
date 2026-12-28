//! From the token of an expansion back to where it was written: in the source, in the arguments of a call, or in the
//! rules of a macro. Each step is what `side.rs` keeps beside a token.
use crate::{
    glob::*,
    lex::*,
    load::X0,
    mac::*,
    side::{Context, DefinedIn, Origin},
};

impl G {
    /// The module of the `macro` that wrote the token at `q`, or `m`. What a `macro_rules!` writes counts as written
    /// where it is called.
    #[cold]
    pub fn site(&self, q: u32, m: ModId) -> ModId {
        match self.scribe(q).map(|c| self.defined_in(c)) {
            Some(DefinedIn::Module(module)) => module,
            _ => m,
        }
    }
    /// Has a `macro` written the token at `q`?
    #[cold]
    pub fn is_scribed(&self, q: u32) -> bool {
        self.scribe(q).is_some()
    }
    /// The context of the token at `q` or of the innermost call around it that a `macro` wrote.
    #[cold]
    pub fn scribe(&self, mut q: u32) -> Option<Context> {
        loop {
            let context = self.ctx(q)?;
            if let DefinedIn::Module(_) = self.defined_in(context) {
                return Some(context);
            }
            q = self.call_of(context);
        }
    }
    /// Goes back from expansion to call until the position is less than `lim`.
    pub fn root(&self, mut q: u32, lim: u32) -> u32 {
        while q >= lim.max(X0) {
            q = match self.origin(q) {
                Origin::Place(from) => from,
                Origin::Body(c) => self.call_of(c),
            };
        }
        q
    }
    /// The position in the source that the token at `q` comes from, or of the outermost call if it was written in a
    /// macro.
    pub fn srcpos(&self, q: u32) -> u32 {
        if q == NONE {
            q
        } else {
            self.root(q, 0)
        }
    }
    /// The same as `srcpos`; the name of a macro stands for its whole path.
    #[inline(never)]
    pub fn callpos(&self, q: u32) -> u32 {
        let mut q = self.srcpos(q);
        if q != NONE && q > 2 && self.tok(q).kind() == k::MACID {
            while self.tok(q - 1).kind() == k::PATH {
                q -= 1;
                if matches!(self.tok(q - 1).kind(), k::IDENT | k::KW) {
                    q -= 1;
                }
            }
        }
        q
    }
    /// The last `fn` at or before `q`, or 0. If a fn that is written has its name or its parameters there it is its
    /// own; who has a `Func` asks `fn_word`.
    pub fn word_before(&self, mut q: u32) -> u32 {
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        q
    }
    /// The `fn` of `f`. The compiler's own have none, and those that are derived: these have the place of their type,
    /// and what is written before that belongs to others.
    pub fn fn_word(&self, f: &Func) -> Option<u32> {
        if f.derived() {
            return None;
        }
        Some(self.word_before(f.sig)).filter(|word| *word != 0)
    }
    /// Where `f` begins, at its first qualifier, or 0 if it has no text.
    #[cold]
    pub fn fn_start(&self, f: &Func) -> u32 {
        let Some(mut q) = self.fn_word(f) else {
            return 0;
        };
        loop {
            let t = self.tok(q - 1);
            if t.kind() == k::KW && matches!(t.payload(), s::UNSAFE | s::CONST | s::ASYNC | s::EXTERN | s::PUB)
                || t.kind() == k::STR
                || t.kind() == k::IDENT && matches!(self.name(t.payload()), "safe" | "default" | "gen")
            {
                q -= 1;
            } else if t.kind() == k::RP {
                let mut p = q - 1;
                while self.tok(p).kind() != k::LP {
                    p -= 1;
                }
                if self.tok(p - 1) != kw(s::PUB) {
                    return q;
                }
                q = p - 1;
            } else {
                return q;
            }
        }
    }
    /// The token that a macro copied to `q`: in its own text or in its arguments.
    pub fn written(&self, mut q: u32) -> u32 {
        while q >= X0 {
            q = self.writer(q);
        }
        q
    }
    /// Where this crate has the token at `q`: in the innermost macro of its own that wrote it, else in the call.
    pub fn text_of(&self, q: u32) -> u32 {
        self.text_in(q, |open| self.own(open))
    }
    /// The same, but a macro of a library counts too.
    pub fn text_of_any(&self, q: u32) -> u32 {
        self.text_in(q, |_| true)
    }
    /// The same for the macros whose text begins at a token for which `counts` holds.
    fn text_in(&self, q: u32, counts: impl Fn(u32) -> bool) -> u32 {
        let mut p = q;
        while p >= X0 && p != NONE {
            let c = match self.origin(p) {
                Origin::Place(from) => {
                    p = from;
                    continue;
                }
                Origin::Body(c) => c,
            };
            let Some(head) = self.head_of(p) else {
                return self.srcpos(q);
            };
            // Whoever passes on an argument leaves the word that it has.
            let passed = c.0 > head.0 || self.call_of(c) != self.call_of(head) || self.body_of(c) != self.body_of(head);
            let open = self.body_of(head).open;
            let of_source = (open >= X0 || open < X0 - PTOKS as u32) && counts(open);
            p = match () {
                _ if open == 0 && passed => self.in_args(p, head),
                _ if open != 0 && (passed || of_source) => self.in_body(p, head),
                _ => None,
            }
            .unwrap_or(self.call_of(head));
        }
        p
    }
    /// Where the token at `q` was written if a macro wrote it, or 0. Only with `lines`.
    pub fn source_of(&self, q: u32) -> u32 {
        if q < X0 {
            return q;
        }
        debug_assert!(((q - X0) as usize) < XMAX, "no position: {q:#x}");
        match self.sources.get((q - X0) as usize) {
            0 => self.origin(q).place().map_or(0, |from| self.source_of(from)),
            s => s,
        }
    }
    /// Where the token at `q` is for debuggers, as rustc's `walk_chain_collapsed` has it: at the outermost call of a
    /// macro that is of another crate than the call, or that the compiler has itself; without such a one where it is
    /// written, be that in a macro.
    #[cold]
    pub fn seen_at(&self, q: u32) -> u32 {
        let (mut p, mut own) = (q, NONE);
        while p >= X0 && p != NONE {
            let c = match self.origin(p) {
                Origin::Place(from) => {
                    p = from;
                    continue;
                }
                Origin::Body(c) => c,
            };
            let (call, open) = (self.call_of(c), self.body_of(c).open);
            let local = open != 0
                && !(X0 - PTOKS as u32..X0).contains(&open)
                && self.crate_at(open).root == self.crate_at(call).root;
            if !local {
                own = NONE;
            } else if own == NONE {
                own = match self.source_of(p) {
                    0 => self.written(p),
                    s => s,
                };
            }
            p = call;
        }
        if own != NONE {
            own
        } else {
            p
        }
    }
    /// The last of the contexts in front of the expansion that the token at `q` is in.
    pub fn head_of(&self, q: u32) -> Option<Context> {
        (X0..q).rev().find(|h| self.tok(*h).kind() == 63).map(|h| Context(h - 1))
    }
    /// The brackets with the arguments of the call at `q`.
    fn args_of(&self, mut q: u32) -> (u32, u32) {
        while !opens(self.tok(q)) {
            q += 1;
        }
        (q, q + self.tok(q).payload())
    }
    /// The token at `q` among the arguments of a macro that the compiler has itself: the first that looks like it.
    fn in_args(&self, q: u32, head: Context) -> Option<u32> {
        let (open, end) = self.args_of(self.call_of(head));
        (open + 1..end).find(|p| self.tok(*p) == self.tok(q) && *p >= X0 && self.origin(*p) == self.origin(q))
    }
    /// From where the macro whose expansion has the token at `q` took it: from its rules or its arguments. An expansion
    /// does not note that, so it is made once more. `head`: the last of its contexts.
    pub fn in_body(&self, q: u32, head: Context) -> Option<u32> {
        let (call, open) = (self.call_of(head), self.body_of(head).open);
        let again = || {
            let mut m = define(self, self.tok(call).payload(), open, DefinedIn::Items, 0);
            let ctxs = std::mem::take(&mut m.ctxs);
            let mut x = X::of_evaluator(self);
            x.marks = true;
            let made = x.expand_marked(&m, call, self.args_of(call), &ctxs);
            let r = made.and_then(|(first, end)| self.made_from(first + (q - head.0 - 2), first, end, q));
            // Nobody asks for it again: with many warnings there are thousands of these, all in one place.
            x.put_aside();
            r
        };
        crate::glob::guard(again).ok().flatten()
    }
    /// From where the token at `p` of the expansion `first..end` with marks is, which has to be the one at `q`.
    fn made_from(&self, mut p: u32, first: u32, end: u32, q: u32) -> Option<u32> {
        if p >= end || self.tok(p) != self.tok(q) {
            return None;
        }
        // Brackets have no mark.
        while p >= first {
            if let Origin::Place(from) = self.origin(p) {
                return Some(from);
            }
            p -= 1;
        }
        None
    }
    /// Where the token at `q` is written if that is in the source or an argument of a macro, and not in a macro.
    pub fn given(&self, mut q: u32) -> Option<u32> {
        while q >= X0 {
            q = self.origin(q).place()?;
        }
        Some(q)
    }
    /// The same for one step: from where the last macro has the token at `q`.
    pub fn writer(&self, q: u32) -> u32 {
        match self.origin(q) {
            Origin::Place(from) => from,
            Origin::Body(c) => match self.body_of(c).open {
                0 => self.call_of(c),
                open => open,
            },
        }
    }
}
