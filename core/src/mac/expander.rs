//! `X` expands calls: it finds the macro, matches the arguments, and writes the expansion.
use super::*;

/// `Macro::at` of a macro that is defined outside of fns.
pub const GLOBAL: u32 = (1 << 26) - 1;
/// The same for a `macro`, plus its module: names in its body mean what they do there.
pub const HYGIENIC: u32 = 1 << 25;

/// A macro defined in a fn: visible while `Fx::scope` of `G::nsym` leads to it. `undo` and `loops`: what was in scope
/// at its definition.
pub struct LocalMac {
    pub(super) m: Rc<Macro>,
    pub(super) prev: u32,
    pub undo: u32,
    pub loops: u32,
}
/// Size of `X::known`.
pub(super) const KNOWN: usize = 256;

/// Expands macros into a piece of the token space that belongs to it alone.
pub struct X<'g> {
    pub(super) g: &'g G,
    pub room: XRoom,
}

/// All of an `X` that borrows nothing, as `Room` is of an `Fx`.
#[derive(Default)]
pub struct XRoom {
    /// See `X::of_evaluator`.
    pub(super) of_evaluator: bool,
    /// The piece, and the next free position in it.
    pub(super) base: u32,
    pub(super) end: u32,
    pub(super) pos: u32,
    pub(super) start: u32,
    /// The changes to another piece since `reset`, and how many of them were made since the last `again`.
    pub(super) jumps: Vec<Jump>,
    pub(super) jumped: usize,
    /// The last expansion that starts with `$p!`, where `$p` is a path, or with a statement, where that is written, and
    /// which of the two: no expression.
    pub unfit: (u32, u32, u32),
    /// What this expansion is of; those in bodies, if there are foreign macros: start, end, and what they are of.
    call: u32,
    notes: Vec<(u32, u32, u64)>,
    pub(super) cur: Vec<Th>,
    pub(super) nxt: Vec<Th>,
    pub(super) bb: Vec<Th>,
    pub(super) ev: Vec<Ev>,
    pub(super) order: Vec<u32>,
    /// Matched fragments: per variable and level of repetition, `(first, number)` in the next level, or `(start, end)`
    /// in the last.
    pub(super) lv: Vec<Vec<(u32, u32)>>,
    /// Repetitions around the transcriber: which one it is at, and how many there are.
    pub(super) reps: Vec<(u32, u32)>,
    /// Per variable: where the transcriber is, (level, index).
    pub(super) at: Vec<(u32, u32)>,
    /// Expansions being read, one within the other.
    pub depth: u32,
    /// `G::lines`
    pub(super) lines: bool,
    pub marks: bool,
    /// Where the rule that got furthest did not match.
    pub(super) far: u32,
    /// After an error: which step of a rule was looked at last.
    pub(super) seen: Option<u32>,
    pub locals: Vec<LocalMac>,
    /// Contexts of expansions of these that say `GLOBAL`: position, index in `locals`.
    home_of: Vec<(Context, u32)>,
    /// Where names are looked up: the module, the last macro of the fn in scope (+ 1), and while items are being
    /// collected the textual scope.
    pub module: u32,
    pub live: u32,
    pub scope: Option<u32>,
    /// While items are collected: exported macros with a higher `Macro::order` come later, so they are not known yet.
    pub until: u32,
    /// Is this the walk that calls foreign macros (order.rs)? Is an expression due where the call is, although there is
    /// a `scope`?
    pub first: bool,
    pub expr: bool,
    /// The textual scope of the fn (`NONE`: not looked up yet), and is it in the source?
    pub(super) home: Cell<(u32, bool)>,
    /// What the `use`s in bodies name, while the items there are collected: (block, name, macro), (block, `NONE`,
    /// module) for a glob, or (block, `IS_MOD | name`, module).
    pub uses: Vec<(u32, u32, Def)>,
    /// What names mean: (textual scope, name, module).
    pub(super) known: Box<[Cell<((u32, u32, u32), Option<&'static Macro>)>]>,
}

impl std::ops::Deref for X<'_> {
    type Target = XRoom;
    #[inline(always)]
    fn deref(&self) -> &XRoom {
        &self.room
    }
}

impl std::ops::DerefMut for X<'_> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut XRoom {
        &mut self.room
    }
}

impl<'g> X<'g> {
    /// With what `put_aside` gave, of the same crate.
    pub fn with(g: &'g G, room: XRoom) -> Self {
        X { g, room }
    }
    /// One for an evaluator: these read bodies in any order, so each may begin in a piece that another one has left,
    /// wherever that is.
    pub fn of_evaluator(g: &'g G) -> Self {
        let mut x = X::new(g);
        x.of_evaluator = true;
        x
    }
    /// All of it but the crate. Its piece goes back to that.
    pub fn put_aside(mut self) -> XRoom {
        self.reset();
        if self.end != 0 {
            self.note_kept();
            self.g.mac.hands_over((self.base, self.end), None, self.g.watched);
            self.g.mac.spare.lock().unwrap().push((self.pos, self.end));
            (self.base, self.pos, self.start, self.end) = (0, 0, 0, 0);
        }
        std::mem::take(&mut self.room)
    }
    pub fn new(g: &'g G) -> Self {
        X {
            g,
            room: XRoom {
                of_evaluator: false,
                lines: g.lines,
                base: 0,
                end: 0,
                pos: 0,
                start: 0,
                jumps: vec![],
                jumped: 0,
                unfit: (0, 0, 0),
                call: 0,
                notes: vec![],
                cur: vec![],
                nxt: vec![],
                bb: vec![],
                ev: vec![],
                order: vec![],
                lv: vec![],
                reps: vec![],
                at: vec![],
                depth: 0,
                marks: false,
                far: 0,
                seen: None,
                locals: vec![],
                home_of: vec![],
                module: 0,
                live: 0,
                scope: None,
                until: NONE,
                first: false,
                expr: false,
                home: Cell::new((NONE, false)),
                uses: vec![],
                known: vec![Cell::new(((NONE, 0, 0), None)); KNOWN].into(),
            },
        }
    }
    /// Forgets all expansions.
    #[inline]
    pub fn reset(&mut self) {
        if self.g.lint.keeps() && self.pos != self.base {
            self.keep();
        }
        // Straight behind `again` the same body is read once more, and is to come to the same pieces.
        if self.pos != self.base || self.jumped != 0 {
            self.jumps.clear();
            self.jumped = 0;
        }
        self.go_back();
        self.unfit.0 = 0;
        self.depth = 0;
        self.home.set((NONE, false));
        self.notes.clear();
        if !self.locals.is_empty() {
            self.locals.clear();
            self.home_of.clear();
        }
    }
    /// The macro in `locals` that the context at `c` is of, or `GLOBAL`.
    #[inline]
    pub fn def_of(&self, c: Context) -> u32 {
        let l = self.g.defined_at(c);
        if l < HYGIENIC {
            l
        } else if self.home_of.is_empty() {
            GLOBAL
        } else {
            self.home_of.iter().rev().find(|x| x.0 == c).map_or(GLOBAL, |x| x.1)
        }
    }
    pub fn pos(&self) -> u32 {
        self.pos
    }
    /// Starts an expansion of the call at `call` with one context per entry of `ctxs`. `body`: where the macro is.
    pub(super) fn begin(&mut self, call: u32, at: u32, body: BodyOf, ctxs: &[Option<Context>]) {
        self.start = self.pos;
        self.call = call;
        self.need(2 * ctxs.len() as u32);
        for c in ctxs {
            self.set(self.pos, call, Side::within(*c));
            self.set(self.pos + 1, tok(63, at), Side::place(0));
            self.g.side.set(self.pos as usize + 1, body.pack());
            self.pos += 2;
        }
    }
    /// The first token of the expansion, after `n` contexts, and its end.
    pub(super) fn done(&mut self, n: usize) -> (u32, u32) {
        self.own1(k::EOF);
        if self.g.mac.procs.peek() {
            self.note();
        }
        (self.start + 2 * n as u32, self.pos - 1)
    }
    #[cold]
    fn note(&mut self) {
        let of = self.place(self.call);
        if self.scope.is_some() {
            crate::pm::note(self.start, self.pos, of);
        } else {
            self.room.notes.push((self.room.start, self.room.pos, of));
        }
    }
    /// Which token is at `p`, however often and wherever the macros that made it are expanded: a hash.
    #[cold]
    pub fn place(&self, p: u32) -> u64 {
        let mix = |a, b| crate::util::mix(a ^ 0x243f_6a88_85a3_08d3, b ^ 0x9E37_79B9_7F4A_7C15);
        if p >= X0 {
            let i = self.notes.partition_point(|x| x.0 <= p);
            if let Some((s, of)) = if i > 0 && p < self.notes[i - 1].1 {
                Some((self.notes[i - 1].0, self.notes[i - 1].2))
            } else {
                crate::pm::made(p)
            } {
                return mix(of, (p - s) as u64);
            }
        }
        mix(1, p as u64)
    }
    /// The name `s` as an expression of its own, seen from the string at `q`; and its end.
    #[cold]
    pub fn word(&mut self, q: u32, s: &str) -> (u32, u32) {
        let g = self.g;
        let mut q = q;
        while g.tok(q).kind() == k::NTO {
            q += 1;
        }
        let Some(sym) = g.new_name(s) else {
            fail(q, "invalid format string")
        };
        self.begin(q, GLOBAL, BodyOf::NO_TEXT, &[None]);
        // `{in}` is `r#in`.
        self.push(
            tok(
                if matches!(sym, s::SELF | s::SELFTY | s::CRATE | s::SUPER | s::UNDERSCORE) {
                    k::KW
                } else {
                    k::IDENT
                },
                sym,
            ),
            Side { origin: g.origin(q), is_raw: false },
        );
        self.done(1)
    }
    /// Expands the call at `p`: the first token of the expansion, its end, and the position after the call.
    pub fn call(&mut self, p: u32) -> (u32, u32, u32) {
        let (m, q, open) = self.find(p);
        let m = m.unwrap_or_else(|| Found::Shared(self.tucked(p, q)));
        if self.depth >= self.g.limit() {
            fail(q, format!("recursion limit reached while expanding `{}!`", self.g.name(self.g.tok(q).payload())));
        }
        // Those that made items are read as they are.
        let made = self.g.made_near(p);
        if !made.is_empty() {
            if let Ok(i) = made.binary_search_by_key(&p, |x| x.0) {
                let x = made[i];
                // It was made before the fns were read, so its contexts say `GLOBAL`. That is right for the items in
                // it, whose bodies are read by others.
                let at = m.at.load(Relaxed);
                if at < HYGIENIC {
                    for i in 1..=m.ctxs.len() as u32 {
                        self.home_of.push((Context(x.1 - 2 * i), at));
                    }
                }
                return (x.1, x.2, open + self.g.tok(open).payload() + 1);
            }
        }
        let (a, b) = self.expand(&m, q, open);
        (a, b, open + self.g.tok(open).payload() + 1)
    }
    /// Defines the `macro_rules!` at `p` in a fn; returns what `live` becomes, and the position after it.
    pub fn local(&mut self, p: u32, undo: u32, loops: u32) -> (u32, u32) {
        let (name, open, after) = rules(self.g, p);
        let m = define(self.g, name, open, self.locals.len() as u32, self.depth);
        self.room
            .locals
            .push(LocalMac { m: Rc::new(m), prev: self.room.live, undo, loops });
        (self.locals.len() as u32, after)
    }
    /// Expands the call of `m` at `call` with the arguments in the brackets at `open`: first token and end.
    fn expand(&mut self, m: &Macro, call: u32, open: u32) -> (u32, u32) {
        // The closure itself, which sees where it is.
        if m.native == Native::Item && self.g.name(m.name) == "iter" {
            return (open + 1, open + self.g.tok(open).payload());
        }
        if m.native == Native::Item {
            self.no_macro(call, self.g.name(m.name));
        }
        if m.native != Native::No {
            return if m.native.foreign() {
                self.bang(m, call, open)
            } else {
                self.native(m.native, call, open)
            };
        }
        let (s, e) = (open + 1, open + self.g.tok(open).payload());
        self.far = call;
        for arm in &m.arms {
            if !self.run::<false>(arm, s, e, call) {
                continue;
            }
            if !arm.idle.is_empty() {
                self.idle(arm);
            }
            self.begin(call, m.at.load(Relaxed), BodyOf { open: m.open, inner: m.inner }, &m.ctxs);
            self.reps.clear();
            self.at.clear();
            self.at.resize(arm.vars.len(), (0, 0));
            self.write(m, arm, 0, arm.out.len());
            return self.done(m.ctxs.len());
        }
        let error = if self.far >= s && self.far < e {
            CompileError::new(self.far, format!("no rules expected {}", no_rule::given(self.g, self.far)))
        } else {
            let text = "unexpected end of macro invocation";
            if s < e {
                CompileError::new(e - 1, text).marking(crate::marks::Extent::Behind)
            } else {
                CompileError::new(call, text)
            }
        };
        let stuck = guard(|| self.stuck(m, s..e, call)).ok().flatten();
        no_rule::explained(self.g, error, m, stuck).raise()
    }
    /// Expands the call of `m`, which has no `ctxs`: then with `marks` all that it writes has the place it is from
    /// beside it.
    #[cold]
    pub fn expand_marked(
        &mut self,
        m: &Macro,
        call: u32,
        (open, end): (u32, u32),
        ctxs: &[Option<Context>],
    ) -> Option<(u32, u32)> {
        let arm = m.arms.iter().find(|arm| self.run::<false>(arm, open + 1, end, call))?;
        if !arm.idle.is_empty() {
            self.idle(arm);
        }
        self.begin(call, GLOBAL, BodyOf { open: m.open, inner: false }, ctxs);
        self.at.resize(arm.vars.len(), (0, 0));
        self.write(m, arm, 0, arm.out.len());
        Some(self.done(ctxs.len()))
    }
    /// What `arm` takes and throws away has to be Rust all the same.
    #[cold]
    fn idle(&self, arm: &Arm) {
        for v in arm.idle.iter().map(|v| &arm.vars[*v as usize]) {
            for &(q, _) in &self.lv[(v.base + v.depth) as usize] {
                if self.g.reads_cut(q) {
                    self.g.unused(q, v.kind);
                }
            }
        }
    }
}
