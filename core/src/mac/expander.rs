//! `X` expands calls: it finds the macro, matches the arguments, and writes the expansion.
use super::*;

/// What a call became.
#[derive(Clone, Copy)]
pub struct Expansion {
    pub first: u32,
    /// The token behind the last one.
    pub end: u32,
    /// The token behind the call.
    pub after: u32,
}

impl Expansion {
    pub fn tokens(&self) -> Range<u32> {
        self.first..self.end
    }
}

/// A macro defined in a fn: visible while `Fx::scope` of `G::nsym` leads to it. `undo` and `loops`: what was in scope
/// at its definition.
pub struct LocalMac {
    pub(super) m: Rc<Macro>,
    pub(super) prev: u32,
    pub undo: u32,
    pub loops: u32,
}
/// The textual scope of a fn, and is it in the source?
#[derive(Clone, Copy)]
pub(super) struct BodyScope {
    pub scope: TextScope,
    pub is_in_source: bool,
}

/// Size of `X::known`.
pub(super) const KNOWN: usize = 256;

/// Expands macros into a piece of the token space that belongs to it alone.
pub struct X<'g> {
    pub(super) g: &'g G,
    pub room: XRoom,
}

/// An expansion that starts with `$p!`, where `$p` is a path, or with a statement: no expression.
#[derive(Clone, Copy)]
pub struct Unfit {
    /// Its first token.
    pub first: u32,
    /// Where the rule has the variable.
    pub variable: u32,
    /// `Path` or `Stmt`.
    pub kind: Fragment,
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
    /// The last expansion that is no expression by what it starts with.
    pub unfit: Option<Unfit>,
    /// What this expansion is of; those in bodies, if there are foreign macros: start, end, and what they are of.
    call: u32,
    notes: Vec<(u32, u32, u64)>,
    pub(super) matcher: Matcher,
    pub(super) lists: Lists,
    /// Expansions being read, one within the other.
    pub depth: u32,
    /// `G::lines`
    pub(super) lines: bool,
    pub marks: bool,
    pub locals: Vec<LocalMac>,
    /// Contexts of expansions of these that say `DefinedIn::Items`, each with its number in `locals`.
    locals_of: Vec<(Context, u32)>,
    /// Where names are looked up: the module, the last macro of the fn in scope (+ 1), and while items are being
    /// collected the textual scope.
    pub module: u32,
    pub live: u32,
    pub scope: Option<TextScope>,
    /// While items are collected: exported macros with a higher `Macro::order` come later, so they are not known yet.
    pub until: u32,
    /// Is this the walk that calls foreign macros (order.rs)? Is an expression due where the call is, although there is
    /// a `scope`?
    pub first: bool,
    pub expr: bool,
    /// Once it was looked up.
    pub(super) home: Cell<Option<BodyScope>>,
    /// What the `use`s in bodies name, while the items there are collected.
    pub uses: Vec<NotedUse>,
    /// What names mean.
    pub(super) known: Box<[Cell<Option<(Question, &'static Macro)>>]>,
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
                unfit: None,
                call: 0,
                notes: vec![],
                depth: 0,
                marks: false,
                matcher: Matcher::default(),
                lists: Lists::default(),
                locals: vec![],
                locals_of: vec![],
                module: 0,
                live: 0,
                scope: None,
                until: NONE,
                first: false,
                expr: false,
                home: Cell::new(None),
                uses: vec![],
                known: vec![Cell::new(None); KNOWN].into(),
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
        self.unfit = None;
        self.depth = 0;
        self.home.set(None);
        self.notes.clear();
        if !self.locals.is_empty() {
            self.locals.clear();
            self.locals_of.clear();
        }
    }
    /// The number in `locals` of the macro that wrote the tokens of `c`, if it is one of the fn.
    #[inline]
    pub fn local_of(&self, c: Context) -> Option<u32> {
        match self.g.defined_in(c) {
            DefinedIn::Body(number) => Some(number),
            _ => self
                .locals_of
                .iter()
                .rev()
                .find(|(context, _)| *context == c)
                .map(|(_, number)| *number),
        }
    }
    pub fn pos(&self) -> u32 {
        self.pos
    }
    /// Starts an expansion of the call at `call` with one context per entry of `ctxs`. `body`: where the macro is.
    pub(super) fn begin(&mut self, call: u32, defined_in: DefinedIn, body: BodyOf, ctxs: &[Option<Context>]) {
        self.start = self.pos;
        self.call = call;
        self.need(2 * ctxs.len() as u32);
        for c in ctxs {
            self.set(self.pos, call, Side::within(*c));
            self.set(self.pos + 1, tok(CONTEXT, defined_in.pack()), Side::place(0));
            self.g.side.set(self.pos as usize + 1, body.pack());
            self.pos += 2;
        }
    }
    /// The first token of the expansion, after `n` contexts, and its end.
    pub(super) fn done(&mut self, n: usize) -> (u32, u32) {
        self.own1(k::EOF);
        if self.g.mac.procs.peek() {
            self.note_expansion();
        }
        (self.start + 2 * n as u32, self.pos - 1)
    }
    #[cold]
    fn note_expansion(&mut self) {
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
        self.begin(q, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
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
    /// Expands the call at `p`.
    pub fn call(&mut self, p: u32) -> Expansion {
        let g = self.g;
        let Call { found, name, open } = self.find(p);
        let m = found.unwrap_or_else(|| Found::Shared(self.tucked(p, name)));
        if self.depth >= g.limit() {
            fail(name, format!("recursion limit reached while expanding `{}!`", g.name(g.tok(name).payload())));
        }
        let after = g.behind_tree(open);
        // Those that made items are read as they are.
        let made = g.made_near(p);
        if !made.is_empty() {
            if let Ok(i) = made.binary_search_by_key(&p, |made| made.0) {
                let (_, first, end) = made[i];
                // It was made before the fns were read, so its contexts say `DefinedIn::Items`. That is right for the
                // items in it, whose bodies are read by others.
                if let DefinedIn::Body(number) = m.defined_in() {
                    for i in 1..=m.ctxs.len() as u32 {
                        self.locals_of.push((Context(first - 2 * i), number));
                    }
                }
                return Expansion { first, end, after };
            }
        }
        let (first, end) = self.expand(&m, name, open);
        Expansion { first, end, after }
    }
    /// Defines the `macro_rules!` at `p` in a fn; returns what `live` becomes, and the position after it.
    pub fn local(&mut self, p: u32, undo: u32, loops: u32) -> (u32, u32) {
        let Definition { name, open, after } = rules(self.g, p);
        let m = define(self.g, name, open, DefinedIn::Body(self.locals.len() as u32), self.depth);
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
        let g = self.g;
        let given = open + 1..open + g.tok(open).payload();
        self.matcher.farthest = call;
        for rule in &m.rules {
            if self.matcher.fits(g, rule, given.clone(), call) {
                self.check_unused(rule);
                self.begin(call, m.defined_in(), BodyOf { open: m.open, inner: m.inner }, &m.ctxs);
                self.write(m, rule);
                return self.done(m.ctxs.len());
            }
        }
        self.fits_no_rule(m, given, call)
    }
    #[cold]
    fn fits_no_rule(&mut self, m: &Macro, given: Range<u32>, call: u32) -> ! {
        let g = self.g;
        let farthest = self.matcher.farthest;
        let at_end = "unexpected end of macro invocation";
        let error = if given.contains(&farthest) {
            CompileError::new(farthest, format!("no rules expected {}", no_rule::given(g, farthest)))
        } else if given.is_empty() {
            CompileError::new(call, at_end)
        } else {
            CompileError::new(given.end - 1, at_end).marking(Extent::Behind)
        };
        let stuck = guard(|| self.matcher.stuck(g, &m.rules, given, call)).ok().flatten();
        no_rule::explained(g, error, m, stuck).raise()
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
        let g = self.g;
        let rule = m.rules.iter().find(|rule| self.matcher.fits(g, rule, open + 1..end, call))?;
        self.check_unused(rule);
        self.begin(call, DefinedIn::Items, BodyOf { open: m.open, inner: false }, ctxs);
        self.write(m, rule);
        Some(self.done(ctxs.len()))
    }
    /// What `rule` takes and throws away has to be Rust all the same.
    fn check_unused(&self, rule: &Rule) {
        for id in &rule.unused {
            for captured in self.matcher.matched.fragments(*id) {
                if self.g.reads_cut(captured.start.at()) {
                    self.g.unused(captured.start.at(), rule[*id].kind);
                }
            }
        }
    }
}
