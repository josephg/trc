//! The second reading of a body, for the borrow checker: from its tokens and the notes of the main pass (`jot.rs`) to a graph of blocks,
//! as rustc's MIR is one, whose statements use, move, borrow or set places. What it does not understand it gives up on: `Stop`.
use super::{jot::*, *};
use std::collections::HashMap;

/// A step from a place to one in it, or where a place starts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum El {
    /// The variable bound at a token.
    Var(u32),
    /// `static mut`, and one that is not, of that name.
    Static,
    Frozen(u32),
    /// A value without a name that a pattern takes apart.
    Value,
    Temp,
    Deref,
    /// What `Deref::deref` or `Index::index` lead to.
    Over,
    /// A field by its global index, or `PART | i` of a tuple.
    Field(u32),
    Index,
    /// An element that a slice pattern names, from the start or (odd) from the end.
    At(u32),
}
pub struct Node {
    pub par: u32,
    pub el: El,
    pub ty: Ty,
    pub root: u32,
    /// Of a variable: the graph it belongs to.
    pub own: u32,
    pub child: u32,
    pub next: u32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Copy,
    Move,
    Ref,
    Mut,
    /// Which variant is it?
    Look,
    /// A variable begins, with a value or without.
    Let,
    Live,
    Set,
}
#[derive(Clone, Copy, Debug)]
pub struct St {
    pub tk: u32,
    pub what: Do,
    pub node: u32,
    /// A closure captures the place.
    pub clo: bool,
}
#[derive(Clone, Copy)]
pub struct Block {
    pub start: u32,
    pub end: u32,
    pub seen: bool,
}
/// A fn, or a closure in it.
#[derive(Default)]
pub struct Graph {
    pub id: u32,
    pub sts: Vec<St>,
    pub blocks: Vec<Block>,
    pub edges: Vec<(u32, u32)>,
    /// A closure with `move`.
    pub mv: bool,
}

/// Reading ends here, for a reason that is in `Reader::why`.
pub struct Stop;
type R<T> = Result<T, Stop>;

#[derive(Clone, Copy)]
enum V {
    /// A place, and where it is written.
    Place(u32, u32),
    /// A value of a type, or `NONE`.
    Val(Ty),
}
const NIL: V = V::Val(NONE);

/// What a pattern binds.
#[derive(Clone, Copy)]
struct Bound {
    tk: u32,
    from: u32,
    mode: u32,
    ty: Ty,
    var: u32,
}
/// A loop, or a block with a label.
struct Loop {
    label: u32,
    brk: u32,
    cont: u32,
}

pub struct Reader<'a, 'g> {
    pub fx: &'a mut Fx<'g>,
    g: &'g G,
    p: u32,
    /// No `Name { .. }` here.
    ns: bool,
    notes: Vec<Jot>,
    /// Where the last note was found: the next is mostly near.
    near: std::cell::Cell<usize>,
    pub nodes: Vec<Node>,
    vars: HashMap<u32, u32, Bh>,
    gr: Graph,
    cur: u32,
    dead: bool,
    loops: Vec<Loop>,
    graphs: u32,
    /// The block that comes next is a statement: its value moves.
    sure: bool,
    /// An argument is taken.
    arg: bool,
    /// Where the value of the pattern that is read is written.
    on: u32,
    /// The first `|` of the `||` here was that at the end of the parameters around.
    half: u32,
    pub done: Vec<Graph>,
    /// Errors that depend on nothing that comes before them.
    /// Where, what, and the place that would be moved out of, or `NONE`.
    pub early: Vec<(u32, String, u32)>,
    /// Per closure that was read, where it starts, and the `Fn` trait that what it does leaves: 3 `Fn`, 2 `FnMut`, 1 `FnOnce`.
    clos: Vec<(u32, u32)>,
    /// The main pass saw something else than this one: no error of this body counts.
    pub odd: bool,
    /// What the pattern of an arm has bound while its guard is read.
    pub guard: Vec<u32>,
    pub why: (u32, &'static str),
    pub gaps: Vec<(u32, &'static str)>,
}

impl<'a, 'g> Reader<'a, 'g> {
    pub fn new(fx: &'a mut Fx<'g>) -> Self {
        let mut notes = std::mem::take(&mut fx.bk.l);
        notes.sort_by_key(Jot::key);
        let g = fx.g;
        let mut r = Reader { fx, g, p: 0, ns: false, notes, near: Default::default(), nodes: vec![], vars: HashMap::with_hasher(Bh), gr: Graph::default(), cur: 0, dead: false, loops: vec![], graphs: 0, sure: false, arg: false, on: 0, half: NONE, done: vec![], early: vec![], clos: vec![], odd: false, guard: vec![], why: (0, ""), gaps: vec![] };
        r.gr.blocks.push(Block { start: 0, end: NONE, seen: true });
        r
    }
    /// Reads the body whose block is at `p`.
    pub fn body(&mut self, p: u32) -> R<()> {
        self.p = p;
        self.block()?;
        self.close();
        let gr = std::mem::take(&mut self.gr);
        self.done.push(gr);
        Ok(())
    }
    /// Reads the value of a constant.
    pub fn value(&mut self, p: u32) -> R<()> {
        self.p = p;
        let v = self.expr()?;
        self.take(v, false);
        self.close();
        let gr = std::mem::take(&mut self.gr);
        self.done.push(gr);
        Ok(())
    }
    /// Gives back the buffer of the notes.
    pub fn end(self) {
        self.fx.bk.l = self.notes;
        self.fx.bk.clear();
    }

    // ------------------------------------------------------------ tokens and notes
    fn t(&self) -> u32 { self.g.tok(self.p) }
    fn kind(&self) -> u32 { self.t() & 63 }
    fn eat(&mut self, t: u32) -> bool {
        let r = self.t() == t;
        self.p += r as u32;
        r
    }
    /// The partner of the bracket at `q`.
    fn close_of(&self, q: u32) -> u32 { q + (self.g.tok(q) >> 6) }
    fn stop<T>(&mut self, why: &'static str) -> R<T> {
        self.why = (self.p, why);
        Err(Stop)
    }
    fn want(&mut self, t: u32) -> R<()> { if self.eat(t) { Ok(()) } else { self.stop("a token that is not expected") } }
    fn gap(&mut self, tk: u32, why: &'static str) { self.gaps.push((tk, why)); }
    fn all(&self, tk: u32, k: u32) -> &[Jot] {
        let key = (tk as u64) << 32 | k as u64;
        let l = &self.notes[..];
        let from = self.near.get();
        let before = |i: usize| i == 0 || l[i - 1].key() < key;
        // The first that is not before `key`: near the last one, or by halves.
        let a = if before(from) {
            let near = l[from..].iter().take(8).take_while(|n| n.key() < key).count();
            if near < 8 { from + near } else { from + 8 + l[from + 8..].partition_point(|n| n.key() < key) }
        } else { l[..from].partition_point(|n| n.key() < key) };
        self.near.set(a);
        let n = l[a..].iter().take_while(|n| n.key() == key).count();
        &l[a..a + n]
    }
    fn note(&self, tk: u32, k: u32) -> Option<Jot> { self.all(tk, k).first().copied() }
    fn full(&self, t: Ty) -> Ty {
        if t == NONE { return NONE; }
        let t = self.fx.norm(t, true);
        if t & LOCAL != 0 { NONE } else { t }
    }
    /// The type noted for the operand before the cursor.
    fn noted(&self) -> Ty { self.note(self.p - 1, TYPE).map_or(NONE, |n| self.full(n.a)) }

    // ------------------------------------------------------------ places
    fn node(&mut self, par: u32, el: El, ty: Ty, own: u32) -> u32 {
        let i = self.nodes.len() as u32;
        let (root, next) = if par == NONE { (i, NONE) } else { (self.nodes[par as usize].root, self.nodes[par as usize].child) };
        self.nodes.push(Node { par, el, ty, root, own, child: NONE, next });
        if par != NONE { self.nodes[par as usize].child = i; }
        i
    }
    fn child(&mut self, par: u32, el: El, ty: Ty) -> u32 {
        let mut i = self.nodes[par as usize].child;
        while i != NONE {
            // `Deref` leads to different types when a method goes on by it more than once, and an index to an element or, with a range, to a slice.
            if self.nodes[i as usize].el == el && (self.nodes[i as usize].ty == ty || !matches!(el, El::Over | El::Index) && (ty == NONE || self.nodes[i as usize].ty == NONE)) { return i; }
            // A place has one type.
            if self.nodes[i as usize].el == el && ty != NONE && !matches!(self.nodes[i as usize].ty, NONE) && !matches!(el, El::Over | El::Index) { self.differs("a place with two types"); }
            i = self.nodes[i as usize].next;
        }
        self.node(par, el, ty, 0)
    }
    pub fn differs(&mut self, why: &'static str) {
        self.odd = true;
        self.gap(self.p, why);
    }
    fn ty(&self, n: u32) -> Ty { self.nodes[n as usize].ty }
    /// The variable bound at `tk`. One that was not bound by what was read is a parameter.
    fn var(&mut self, tk: u32, own: u32) -> u32 {
        if let Some(n) = self.vars.get(&tk) { return *n; }
        let l = self.all(tk, BINDS);
        let ty = l.last().map_or(NONE, |n| n.a);
        let ty = self.full(ty);
        let n = self.node(NONE, El::Var(tk), ty, own);
        self.vars.insert(tk, n);
        n
    }
    fn pointer(&self, ty: Ty) -> bool { ty != NONE && mods(ty) != 0 }
    /// What `*` on this type leads to, if that is no call.
    fn inner(&self, ty: Ty) -> Option<Ty> {
        if ty == NONE { return Some(NONE); }
        if mods(ty) != 0 { return Some(self.g.deref(ty).1); }
        if self.g.is_box(ty) { return Some(self.g.boxed(ty)); }
        None
    }
    fn mutref(&self, ty: Ty) -> bool { self.pointer(ty) && self.g.deref(ty).0 == MUTREF }
    /// Does a use of a value of this type move it? What is not known does not.
    fn moves(&self, ty: Ty) -> bool { ty != NONE && self.fx.builtin(COPY, ty) == 0 }
    /// Goes on from place `n` to one of type `to`, as a method finds its receiver.
    fn walk(&mut self, mut n: u32, to: Ty) -> u32 {
        loop {
            let ty = self.ty(n);
            if ty == to || ty == NONE || to == NONE { return n; }
            match self.inner(ty) {
                Some(t) => n = self.child(n, El::Deref, t),
                None => return self.child(n, El::Over, to),
            }
        }
    }
    /// Is `f` a field of the type itself?
    fn has(&self, ty: Ty, f: u32) -> bool {
        if ty == NONE { return true; }
        if mods(ty) != 0 { return false; }
        if f & PART != 0 { return matches!(self.g.tys[ty as usize], Tk::Tuple(..)); }
        self.g.adt(ty).is_some_and(|a| f.wrapping_sub(a.fields) < a.nfields)
    }
    /// The field of `n` that a note tells of; the steps through `Deref::deref` are noted from `a` to `b`.
    fn field(&mut self, mut n: u32, f: Jot, a: u32, b: u32) -> u32 {
        let over: Vec<Ty> = (a..b).flat_map(|q| self.all(q, OVER)).map(|x| x.a).collect();
        let mut over = over.into_iter();
        let ty = self.full(f.b);
        while !self.has(self.ty(n), f.a) {
            match self.inner(self.ty(n)) {
                Some(t) => n = self.child(n, El::Deref, t),
                None => {
                    let Some(t) = over.next() else { return self.child(n, El::Over, ty) };
                    let t = self.full(t);
                    n = self.child(n, El::Over, t);
                }
            }
        }
        self.child(n, El::Field(f.a), ty)
    }
    /// The type of a field, for what no note tells.
    fn field_ty(&mut self, ty: Ty, f: u32) -> Ty {
        if ty == NONE { return NONE; }
        let t = self.g.fields[f as usize].ty;
        let app = matches!(self.g.tys[ty as usize], Tk::App(..));
        let r = if self.g.plain(ty) && !app { self.fx.plain_ty(t) } else if self.g.canon(ty) { self.fx.nz(t) } else if !app { self.fx.plain_ty(t) } else {
            let gv = self.fx.app_args(ty);
            self.fx.inst(t, gv)
        };
        self.full(r)
    }
    /// The value as a place, if its type is known.
    fn placed(&mut self, v: V, tk: u32) -> V {
        let V::Val(ty) = v else { return v };
        let id = self.gr.id;
        V::Place(self.node(NONE, El::Temp, ty, id), tk)
    }

    // ------------------------------------------------------------ the graph
    fn label(&mut self) -> u32 {
        self.gr.blocks.push(Block { start: 0, end: 0, seen: false });
        self.gr.blocks.len() as u32 - 1
    }
    fn close(&mut self) {
        let n = self.gr.sts.len() as u32;
        let b = &mut self.gr.blocks[self.cur as usize];
        if b.end == NONE { b.end = n; }
    }
    /// From here also to `l`.
    fn edge(&mut self, l: u32) {
        if self.dead { return; }
        self.gr.edges.push((self.cur, l));
        self.gr.blocks[l as usize].seen = true;
    }
    fn jump(&mut self, l: u32) {
        self.edge(l);
        self.dead = true;
    }
    /// The block `l` begins; what comes before does not go on to it by itself.
    fn start(&mut self, l: u32) {
        self.close();
        let n = self.gr.sts.len() as u32;
        let b = &mut self.gr.blocks[l as usize];
        (b.start, b.end) = (n, NONE);
        (self.cur, self.dead) = (l, !b.seen);
    }
    fn join(&mut self, l: u32) {
        self.edge(l);
        self.start(l);
    }
    /// To `l`, or on.
    fn fork(&mut self, l: u32) {
        self.edge(l);
        let n = self.label();
        self.join(n);
    }
    fn push(&mut self, tk: u32, what: Do, node: u32) { if !self.dead { self.gr.sts.push(St { tk, what, node, clo: false }); } }
    /// If `n` is in a union, that: what moves out of a field, or is put there, counts for all of it.
    fn union_of(&self, n: u32) -> u32 {
        let (mut i, mut r) = (n, n);
        while self.nodes[i as usize].par != NONE {
            let (up, field) = (self.nodes[i as usize].par, matches!(self.nodes[i as usize].el, El::Field(_)));
            let ty = self.ty(up);
            if field && ty != NONE && mods(ty) == 0 && self.g.adt(ty).is_some_and(|a| a.kind != 3 && a.repr & crate::attr::UNION != 0) { r = up; }
            if self.nodes[i as usize].el == El::Deref { break; }
            i = up;
        }
        r
    }
    /// Place `n` is used. If a call of `deref` or `index` leads there, what is used is what that borrows.
    fn act(&mut self, tk: u32, what: Do, n: u32) {
        let n = self.union_of(n);
        // Behind a raw pointer: finding that changes nothing.
        let (mut i, mut over, mut raw, mut read) = (n, NONE, false, false);
        while i != NONE {
            let (el, up) = (self.nodes[i as usize].el, self.nodes[i as usize].par);
            if el == El::Over { (over, read) = (i, raw); }
            if el == El::Deref && up != NONE { let t = self.ty(up); raw |= t != NONE && mods(t) != 0 && self.g.deref(t).0 > MUTREF; }
            i = up;
        }
        if !self.dead {
            if what == Do::Move { if let Some(m) = self.cannot_move(n) { self.early.push((tk, m, n)); } }
            if !self.guard.is_empty() { if let Some(m) = self.in_guard(what, n) { self.early.push((tk, m, NONE)); } }
        }
        if over == NONE { return self.push(tk, what, n); }
        let what = if matches!(what, Do::Mut | Do::Set) && !read { Do::Mut } else { Do::Ref };
        let base = self.nodes[over as usize].par;
        self.push(tk, what, base);
    }
    /// The value is taken. `sure`: a `&mut` really moves; elsewhere it may be borrowed again.
    fn take(&mut self, v: V, sure: bool) {
        let V::Place(n, tk) = v else { return };
        let ty = self.ty(n);
        if ty == t::NEVER {
            self.act(tk, Do::Copy, n);
            self.dead = true;
            return;
        }
        if !sure && self.mutref(ty) {
            let t = self.g.deref(ty).1;
            let n = self.child(n, El::Deref, t);
            // The value of a block is made another at its end. Behind a `&` it can only have become one,
            // or it was made one where the main pass says nothing: with arguments it does.
            let end = self.kind() == k::RC && self.note(self.p, SHARED).is_some();
            let shared = end || self.note(self.p - 1, SHARED).is_some() || !self.arg && self.frozen(n).is_some();
            return self.act(tk, if shared { Do::Ref } else { Do::Mut }, n);
        }
        let what = if self.moves(ty) { Do::Move } else { Do::Copy };
        self.act(tk, what, n);
    }
    fn borrow(&mut self, v: V, what: Do) { if let V::Place(n, tk) = v { self.act(tk, what, n); } }

    // ------------------------------------------------------------ expressions
    fn at_end(&self) -> bool { matches!(self.kind(), k::EOF | k::NTC | k::SEMI | k::RC | k::RP | k::RB | k::COMMA | k::FATARROW) || self.ns && self.kind() == k::LC }
    /// Reads with names before `{` as in brackets.
    fn free<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let ns = std::mem::replace(&mut self.ns, false);
        let r = f(self);
        self.ns = ns;
        r
    }
    fn expr(&mut self) -> R<V> {
        let at = self.p;
        if let Some(eq) = self.apart() { return self.destructure(eq); }
        if matches!(self.t(), k::DOT2 | k::DOT2EQ) { return self.range(None); }
        let mark = (self.gr.sts.len(), self.gr.blocks.len(), self.gr.edges.len(), self.cur, self.dead, self.done.len());
        let early = self.early.len();
        let l = self.binary(1)?;
        let t = self.t();
        if matches!(t, k::DOT2 | k::DOT2EQ) { return self.range(Some(l)); }
        if t.wrapping_sub(k::EQ) > k::OREQ - k::EQ { return Ok(l); }
        let over = self.note(self.p, OP).is_some();
        self.p += 1;
        if over {
            self.borrow(l, Do::Mut);
            let r = self.expr()?;
            self.take(r, false);
            return Ok(NIL);
        }
        if t != k::EQ {
            let r = self.expr()?;
            self.take(r, false);
            self.borrow(l, Do::Copy);
            self.borrow(l, Do::Set);
            return Ok(NIL);
        }
        // The value comes first, then the place: it is read once more.
        self.gr.sts.truncate(mark.0);
        self.gr.blocks.truncate(mark.1);
        self.gr.edges.truncate(mark.2);
        (self.cur, self.dead) = (mark.3, mark.4);
        self.done.truncate(mark.5);
        if !self.dead { self.gr.blocks[self.cur as usize].end = NONE; }
        self.early.truncate(early);
        let r = self.expr()?;
        // `S { a, .. } = x`, `S(a, b) = x`: of a place only parts may move, which ones is not looked at.
        let parts = matches!(l, V::Val(_));
        if !parts { self.take(r, false); }
        let end = std::mem::replace(&mut self.p, at);
        if parts {
            self.free(|s| s.set_parts())?;
            self.p = end;
            return Ok(NIL);
        }
        let l = self.binary(1)?;
        self.p = end;
        if let V::Place(n, _) = l { self.act(at, Do::Set, n); }
        Ok(NIL)
    }
    fn range(&mut self, from: Option<V>) -> R<V> {
        if let Some(v) = from { self.take(v, false); }
        self.p += 1;
        if !self.at_end() {
            let v = self.binary(1)?;
            self.take(v, false);
        }
        Ok(NIL)
    }
    /// If a pattern that is assigned to starts here: where its `=` is.
    fn apart(&self) -> Option<u32> {
        let t = self.t();
        if t == kw(s::UNDERSCORE) { return (self.g.tok(self.p + 1) == k::EQ).then_some(self.p + 1); }
        if !matches!(t & 63, k::LP | k::LB | k::NTO) { return None; }
        let e = self.close_of(self.p) + 1;
        (self.g.tok(e) == k::EQ && self.fx.takes_apart(self.p)).then_some(e)
    }
    /// The same for a macro whose expansion is `a..b`.
    #[cold]
    #[inline(never)]
    fn mac_apart(&self, mut a: u32, mut b: u32) -> bool {
        while let Some(m) = self.note(a, MACRO).filter(|_| self.close_of(self.fx.call_at(a) + 2) + 1 == b) { (a, b) = (m.a, m.b); }
        self.fx.apart_in(a, b)
    }
    fn destructure(&mut self, eq: u32) -> R<V> {
        let at = std::mem::replace(&mut self.p, eq + 1);
        // Of a place only parts may move, which ones is not looked at.
        self.expr()?;
        let end = std::mem::replace(&mut self.p, at);
        self.free(|s| s.set_parts())?;
        self.p = end;
        Ok(NIL)
    }
    fn set_parts(&mut self) -> R<()> {
        let t = self.t();
        if t == kw(s::UNDERSCORE) || t == k::DOT2 {
            self.p += 1;
            return Ok(());
        }
        // A `..` that a macro was given.
        if t & 63 == k::NTO { let n = self.fx.rest_at(self.p, true); if n != 0 { self.p += n; return Ok(()); } }
        if let Some((a, b, after)) = self.expansion().filter(|x| matches!(self.g.tok(x.2) & 63, k::COMMA | k::RP | k::RB | k::RC | k::EQ | k::NTC | k::EOF)) {
            self.p = a;
            self.set_parts()?;
            if self.p != b { return self.stop("an expansion"); }
            self.p = after;
            return Ok(());
        }
        let mut names = false;
        if matches!(t & 63, k::IDENT | k::KW | k::PATH | k::LT) && self.note(self.p, USE).is_none() {
            let q = self.g.skip_path(self.p);
            names = self.g.tok(q) & 63 == k::LC;
            if names || self.g.tok(q) & 63 == k::LP { self.p = q; }
        }
        let t = self.t();
        let c = self.g.tok(self.close_of(self.p) + 1) & 63;
        if matches!(t & 63, k::LP | k::LB | k::LC) && matches!(c, k::COMMA | k::RP | k::RB | k::RC | k::EQ | k::NTC | k::EOF) {
            let end = self.close_of(self.p);
            self.p += 1;
            while self.p < end {
                if names && self.g.tok(self.p + 1) == k::COLON { self.p += 2; }
                self.set_parts()?;
                if !self.eat(k::COMMA) && self.p != end { return self.stop("a pattern that is assigned to"); }
            }
            self.p += 1;
            return Ok(());
        }
        let tk = self.p;
        let v = self.binary(1)?;
        if !matches!(self.kind(), k::COMMA | k::RP | k::RB | k::RC | k::EQ | k::NTC | k::EOF) { return self.stop("a pattern that is assigned to"); }
        let V::Place(n, _) = v else { return self.stop("a pattern that is assigned to") };
        self.act(tk, Do::Set, n);
        Ok(())
    }
    fn binary(&mut self, min: u8) -> R<V> {
        if min == 1 && self.group().is_some_and(|q| matches!(self.g.tok(q), k::ANDAND | k::OROR)) {
            let no = self.label();
            self.cond(no)?;
            self.join(no);
            return Ok(NIL);
        }
        let mut l = self.unary()?;
        loop {
            let t = self.t();
            if t == kw(s::AS) {
                self.cast(l);
                self.p = self.g.skip_ty(self.p + 1);
                l = NIL;
                continue;
            }
            if t >= 64 { return Ok(l); }
            let pr = PREC[t as usize];
            if pr == 0 || pr < min { return Ok(l); }
            self.p += 1;
            match pr {
                1 | 2 => {
                    self.p -= 1;
                    let no = self.label();
                    self.cond_on(Some(l), no)?;
                    self.join(no);
                }
                3 => {
                    // `~~5`, see `mac::PRELUDE`.
                    if self.t() == odd::TRAP { self.p += 3; }
                    self.compared(l);
                    let r = self.binary(4)?;
                    self.compared(r);
                }
                _ => {
                    self.take(l, false);
                    let r = self.binary(pr + 1)?;
                    self.take(r, false);
                }
            }
            l = NIL;
        }
    }
    /// `v as ..`, with the cursor at `as`: a `&mut` lends what it leads to, to be changed or not.
    fn cast(&mut self, v: V) {
        let V::Place(n, tk) = v else { return };
        let ty = self.ty(n);
        if !self.mutref(ty) { return self.take(v, false); }
        let (a, mut q) = (self.g.tok(self.p + 1), self.p + 2);
        if self.g.tok(q) & 63 == k::LIFE { q += 1; }
        let changed = matches!(a, k::AND | k::STAR) && self.g.tok(q) == kw(s::MUT);
        let to = self.g.deref(ty).1;
        let n = self.child(n, El::Deref, to);
        self.act(tk, if changed { Do::Mut } else { Do::Ref }, n);
    }
    fn compared(&mut self, v: V) {
        let V::Place(n, _) = v else { return };
        let ty = self.ty(n);
        self.borrow(v, if self.moves(ty) { Do::Ref } else { Do::Copy });
    }
    fn unary(&mut self) -> R<V> {
        if crate::par::here() < self.fx.low { return self.stop("nested too deeply"); }
        let (t, at) = (self.t(), self.p);
        match t & 63 {
            k::MINUS | k::BANG => {
                self.p += 1;
                let v = self.unary()?;
                self.take(v, false);
                Ok(NIL)
            }
            k::STAR => {
                let stars = (self.p..).take_while(|q| self.g.tok(*q) == k::STAR).count() as u32;
                self.p += stars;
                let v = self.unary()?;
                let ty = self.noted();
                let V::Place(mut n, _) = (match v { V::Val(NONE) => self.placed(V::Val(ty), at), v => self.placed(v, at) }) else { unreachable!() };
                if self.ty(n) == NONE { self.nodes[n as usize].ty = ty; }
                // All that `*` calls is noted at the end, that of the last `*` first.
                let mut calls = 0;
                for _ in 0..stars {
                    n = match self.inner(self.ty(n)) {
                        Some(t) => self.child(n, El::Deref, t),
                        None => {
                            let to = self.all(self.p - 1, OVER).get(calls).map_or(NONE, |x| x.a);
                            calls += 1;
                            let to = self.full(to);
                            self.child(n, El::Over, to)
                        }
                    };
                }
                Ok(V::Place(n, at))
            }
            k::AND | k::ANDAND => {
                self.p += 1;
                let next = self.g.tok(self.p + 1);
                let raw = t == k::AND && self.kind() == k::IDENT && (next == kw(s::CONST) || next == kw(s::MUT)) && self.g.name(self.t() >> 6) == "raw";
                if raw { self.p += 1; }
                if raw { self.eat(kw(s::CONST)); }
                let m = self.eat(kw(s::MUT));
                let v = self.unary()?;
                if let V::Place(n, _) = v { self.act(at, if m { Do::Mut } else { Do::Ref }, n); }
                let ty = match v { V::Place(n, _) => self.ty(n), V::Val(t) => t };
                if raw || t == k::ANDAND || ty == NONE { return Ok(NIL); }
                Ok(V::Val(self.g.ptr_to(ty, if m { MUTREF } else { REF })))
            }
            _ => {
                let v = self.primary()?;
                self.postfix(v, at)
            }
        }
    }
    fn postfix(&mut self, mut v: V, at: u32) -> R<V> {
        loop {
            let t = self.t();
            if !matches!(t & 63, k::DOT | k::LB | k::LP) && t != odd::QUEST { return Ok(v); }
            if t & 63 == k::LP && matches!(v, V::Val(_)) && self.note(self.p, CALLEE).is_none() {
                self.args()?;
                v = NIL;
                continue;
            }
            let ty = self.noted();
            match v {
                V::Val(_) => v = self.placed(V::Val(ty), at),
                V::Place(n, _) => if self.ty(n) == NONE { self.nodes[n as usize].ty = ty; },
            }
            let V::Place(n, _) = v else { unreachable!() };
            v = match t & 63 {
                k::DOT => self.member(v, n, at)?,
                k::LB => self.index(n, at)?,
                k::LP => {
                    self.callee(v, n);
                    self.args()?;
                    NIL
                }
                _ => {
                    self.p += 1;
                    self.take(v, true);
                    let out = self.loops.iter().rev().find(|x| x.label == TRY).map(|x| x.brk);
                    if let Some(l) = out { self.fork(l); }
                    NIL
                }
            };
        }
    }
    fn member(&mut self, v: V, n: u32, at: u32) -> R<V> {
        self.p += 1;
        let (t, nt) = (self.t(), self.p);
        self.p += 1;
        if t == kw(s::AWAIT) {
            self.take(v, true);
            return Ok(NIL);
        }
        if t & 63 == k::FLOAT {
            let mut q = nt;
            if self.g.tok_text(t).ends_with('.') {
                self.p += 1;
                q = self.p - 1;
            }
            let [a, b, ..] = *self.all(q, FIELD) else { return self.stop("a field without a note") };
            let n = self.field(n, a, q, q + 1);
            return Ok(V::Place(self.field(n, b, q, q + 1), at));
        }
        if self.t() == k::PATH { self.p = self.g.skip_angles(self.p + 1); }
        if self.kind() != k::LP || t & 63 == k::INT {
            let Some(f) = self.note(nt, FIELD) else { return self.stop("a field without a note") };
            return Ok(V::Place(self.field(n, f, nt, nt + 1), at));
        }
        match self.note(nt, METHOD) {
            None => {
                // One that is built in, of a number or a pointer.
                let ty = self.ty(n);
                if ty == NONE { self.gap(nt, "a method without a note"); }
                self.compared(v);
            }
            Some(m) => {
                let to = self.full(m.b);
                let n = self.walk(n, to);
                match m.a {
                    REF => self.act(at, Do::Ref, n),
                    MUTREF => self.act(at, Do::Mut, n),
                    _ => self.take(V::Place(n, at), false),
                }
            }
        }
        self.args()?;
        Ok(NIL)
    }
    fn callee(&mut self, v: V, n: u32) {
        let Some(c) = self.note(self.p, CALLEE) else {
            let ty = self.ty(n);
            if ty == NONE || self.moves(ty) { self.gap(self.p, "a call without a note"); }
            return self.compared(v);
        };
        let to = self.full(c.b);
        let V::Place(_, at) = v else { return };
        match c.a {
            1 => self.take(v, true),
            2 => {
                if self.reads_only(to) { self.differs("a closure that is only `FnMut` for the main pass"); }
                let n = self.walk(n, to);
                self.act(at, Do::Mut, n);
            }
            _ => self.compared(v),
        }
    }
    /// Is that a closure that was read here and changes nothing?
    fn reads_only(&self, ty: Ty) -> bool {
        if ty == NONE || mods(ty) != 0 { return false; }
        let Tk::Closure(c, _) = self.g.tys[ty as usize] else { return false };
        let tk = self.g.clos[c as usize].tok;
        self.clos.iter().any(|x| *x == (tk, 3))
    }
    /// The type of place `n` was that of a value that the main pass took out of a place or bound to a name.
    pub fn taken(&self, n: u32) -> bool {
        let ty = self.ty(n);
        // Nobody can move what has no size. The parts of an array have no type here, but are moved only where a pattern gives them a name.
        let mut up = n;
        while up != NONE && !matches!(self.nodes[up as usize].el, El::At(_)) { up = self.nodes[up as usize].par; }
        self.g.no_size(ty) || ty == NONE && up != NONE || self.notes.iter().any(|x| (x.k == TAKEN || x.k == BINDS && x.b == 0) && self.full(x.a) == ty || x.k == CALLEE && x.a == 1 && self.full(x.b) == ty)
    }
    /// The arguments in the brackets at the cursor, and the call.
    fn args(&mut self) -> R<()> {
        let end = self.close_of(self.p);
        self.p += 1;
        self.free(|s| s.list(end, true))?;
        self.p = end + 1;
        if let Some(x) = self.note(end, ENDS) {
            let ty = self.full(x.a);
            if ty != NONE && self.empty(ty) { self.dead = true; }
        }
        Ok(())
    }
    /// Has this type no values? Most calls give one of few types.
    fn empty(&mut self, ty: Ty) -> bool {
        if ty == t::NEVER { return true; }
        let (bk, module) = (&mut self.fx.bk, self.fx.module);
        if bk.from != module {
            bk.none.clear();
            bk.from = module;
        }
        if let Some(x) = bk.none.get(&ty) { return *x; }
        let r = self.fx.has_none(ty);
        self.fx.bk.none.insert(ty, r);
        r
    }
    /// Values up to `end`, with commas.
    fn list(&mut self, end: u32, args: bool) -> R<()> {
        while self.p < end {
            if self.kind() == k::HASH && self.cut(end) { continue; }
            let v = self.expr()?;
            let sure = args && self.note(self.p - 1, MOVED).is_some();
            self.arg = args;
            self.take(v, sure);
            self.arg = false;
            if !self.eat(k::COMMA) && self.p != end { return self.stop("a list"); }
        }
        Ok(())
    }
    /// Skips the attributes at the cursor. True if they cut out the element behind them.
    fn cut(&mut self, end: u32) -> bool {
        let (q, r) = crate::collect::attrs(self.g, self.p);
        self.p = q;
        if r & crate::collect::OFF == 0 { return false; }
        self.p = self.g.skip_field(q, end);
        true
    }
    fn index(&mut self, n: u32, at: u32) -> R<V> {
        let (q, end) = (self.p, self.close_of(self.p));
        self.p += 1;
        let v = self.free(|s| s.expr())?;
        self.take(v, false);
        if self.p != end { return self.stop("an index"); }
        self.p += 1;
        if let Some(x) = self.note(end, INDEX) {
            // What is indexed is behind all references.
            let mut n = n;
            while self.pointer(self.ty(n)) {
                let t = self.g.deref(self.ty(n)).1;
                n = self.child(n, El::Deref, t);
            }
            let ty = self.full(x.a);
            return Ok(V::Place(self.child(n, El::Over, ty), at));
        }
        let mut over: std::vec::IntoIter<Ty> = (q - 1..q + 1).flat_map(|q| self.all(q, OVER)).map(|x| x.a).collect::<Vec<_>>().into_iter();
        let mut n = n;
        loop {
            let ty = self.ty(n);
            if ty == NONE { return Ok(V::Place(self.child(n, El::Index, NONE), at)); }
            if mods(ty) == 0 { if let Tk::Array(e, _) | Tk::Slice(e) = self.g.tys[ty as usize] {
                // By a range it is no element.
                let e = if self.g.adt(e).is_none() && e < t::NPRIM { e } else { NONE };
                return Ok(V::Place(self.child(n, El::Index, e), at));
            } }
            n = match self.inner(ty) {
                Some(t) => self.child(n, El::Deref, t),
                None => {
                    let t = over.next().unwrap_or(NONE);
                    let t = self.full(t);
                    self.child(n, El::Over, t)
                }
            };
        }
    }

    // ------------------------------------------------------------ operands
    fn primary(&mut self) -> R<V> {
        let (t, at) = (self.t(), self.p);
        match t & 63 {
            k::INT..=k::BSTR => {
                self.p += 1;
                self.eat(odd::SUFFIX);
                Ok(NIL)
            }
            k::LP => self.paren(),
            k::LB => self.array(),
            k::LC => self.block(),
            k::OR | k::OROR => self.closure(),
            k::LIFE => {
                self.p += 2;
                if self.kind() != k::LC { return self.looped(t >> 6); }
                let brk = self.label();
                self.loops.push(Loop { label: t >> 6, brk, cont: NONE });
                self.block()?;
                self.loops.pop();
                self.join(brk);
                Ok(NIL)
            }
            k::NTO => {
                let end = self.close_of(self.p);
                if self.g.tok(end) >> 6 == fr::PATH {
                    self.p += 1;
                    let v = self.path()?;
                    if self.p < end { return self.stop("a path"); }
                    if self.p == end { self.p += 1; }
                    return if self.kind() == k::LC && !self.ns { self.literal(at) } else { Ok(v) };
                }
                self.p += 1;
                let v = self.free(|s| s.expr())?;
                if self.p != end { return self.stop("a fragment"); }
                self.p += 1;
                Ok(v)
            }
            k::HASH => {
                let (q, r) = crate::collect::attrs(self.g, self.p);
                if r & crate::collect::OFF != 0 { return self.stop("an expression that is cut out"); }
                self.p = q;
                self.unary()
            }
            k::ODD if t == odd::TRAP => self.trap(),
            k::KW => self.keyword(t >> 6),
            k::IDENT | k::MACID | k::PATH | k::LT | k::SHL => self.path(),
            _ => self.stop("an operand"),
        }
    }
    fn keyword(&mut self, w: u32) -> R<V> {
        let next = self.g.tok(self.p + 1);
        match w {
            s::TRUE | s::FALSE => {
                self.p += 1;
                Ok(NIL)
            }
            // In a pattern that is assigned to, which is read once more as one.
            s::UNDERSCORE => {
                self.p += 1;
                Ok(NIL)
            }
            s::IF => self.if_(),
            s::MATCH => self.match_(),
            s::LOOP | s::WHILE => self.looped(NONE),
            s::FOR if next != k::LT => self.looped(NONE),
            s::UNSAFE => {
                self.p += 1;
                self.block()
            }
            s::CONST if next & 63 == k::LC => {
                self.p += 1;
                self.block()
            }
            s::TRY if next & 63 == k::LC => {
                self.p += 1;
                let brk = self.label();
                self.loops.push(Loop { label: TRY, brk, cont: NONE });
                self.block()?;
                self.loops.pop();
                self.join(brk);
                Ok(NIL)
            }
            s::MOVE | s::CONST | s::ASYNC | s::STATIC => self.closure(),
            s::RETURN => {
                self.p += 1;
                let ns = std::mem::replace(&mut self.ns, false);
                if !self.at_end() {
                    let v = self.expr()?;
                    self.take(v, false);
                }
                self.ns = ns;
                self.dead = true;
                Ok(NIL)
            }
            s::BREAK | s::CONTINUE => self.leave(w == s::CONTINUE),
            s::SELF | s::SELFTY | s::CRATE | s::SUPER | s::NPRE.. => self.path(),
            _ => self.stop("a keyword"),
        }
    }
    fn leave(&mut self, again: bool) -> R<V> {
        self.p += 1;
        let i = if self.kind() == k::LIFE {
            let l = self.t() >> 6;
            self.p += 1;
            self.loops.iter().rposition(|x| x.label == l)
        } else { self.loops.iter().rposition(|x| x.cont != NONE) };
        let Some(i) = i else { return self.stop("a loop that is not found") };
        let Loop { brk, cont, .. } = self.loops[i];
        if again {
            self.jump(cont);
            return Ok(NIL);
        }
        if !self.at_end() {
            let v = self.free(|s| s.expr())?;
            self.take(v, false);
        }
        self.jump(brk);
        Ok(NIL)
    }
    /// The call of a macro whose path starts at the cursor: its expansion, and the position behind it.
    fn expansion(&self) -> Option<(u32, u32, u32)> {
        let m = self.note(self.p, MACRO)?;
        let mut q = self.p;
        while self.g.tok(q) & 63 != k::MACID { q += 1; }
        Some((m.a, m.b, self.close_of(q + 2) + 1))
    }
    fn path(&mut self) -> R<V> {
        let at = self.p;
        if let Some(u) = self.note(at, USE) {
            if u.a == NONE { return self.stop("a variable that is not known"); }
            self.p += 1;
            return Ok(V::Place(self.var(u.a, 0), at));
        }
        if let Some((a, b, after)) = self.expansion() {
            if self.g.tok(after) == k::EQ && self.g.tok(at - 1) != k::STAR && self.mac_apart(a, b) { return self.destructure(after); }
            self.p = a;
            let v = self.free(|s| s.expr())?;
            if self.p != b && !(self.t() == k::SEMI && self.p + 1 == b) { return self.stop("an expansion"); }
            self.p = after;
            return Ok(v);
        }
        if self.kind() == k::MACID { return self.stop("a macro without a note"); }
        if self.kind() == k::IDENT && self.g.tok(at + 1) == k::HASH && self.g.name(self.t() >> 6) == "builtin" {
            if self.g.name(self.g.tok(at + 2) >> 6) != "offset_of" { return self.stop("`builtin #`"); }
            self.p = self.close_of(at + 3) + 1;
            return Ok(NIL);
        }
        let mut v = NIL;
        if let Some(x) = self.note(at, PATH) {
            self.p = x.b;
            if dk(x.a) == d::CONST {
                let c = &self.g.consts[di(x.a)];
                let el = match c.kind { 0 => El::Temp, 1 => El::Frozen(c.name), _ => El::Static };
                if c.kind != 0 { let ty = self.full(c.ty); v = V::Place(self.node(NONE, el, ty, 0), at); }
            }
        } else {
            self.p = self.g.skip_path(at);
        }
        if self.kind() == k::LC && !self.ns { return self.literal(at); }
        Ok(v)
    }
    /// `{ field: value, ..base }`, behind the path at `at`.
    fn literal(&mut self, at: u32) -> R<V> {
        let end = self.close_of(self.p);
        if self.g.tok(end + 1) == k::EQ {
            // A pattern that is assigned to: see `set_parts`.
            self.p = end + 1;
            return Ok(NIL);
        }
        let Some(x) = self.note(self.p, LIT) else { return self.stop("a struct without a note") };
        self.p += 1;
        let mut seen = vec![];
        let ns = std::mem::replace(&mut self.ns, false);
        while self.p < end {
            if self.kind() == k::HASH && self.cut(end) { continue; }
            if self.eat(k::DOT2) {
                let b = self.expr()?;
                self.rest(b, x.a, &seen);
                break;
            }
            seen.push(self.t());
            if self.g.tok(self.p + 1) == k::COLON { self.p += 2; }
            let v = self.expr()?;
            self.take(v, false);
            if !self.eat(k::COMMA) && self.p != end { return self.stop("a struct"); }
        }
        if self.p != end { return self.stop("a struct"); }
        self.ns = ns;
        self.p = end + 1;
        let _ = at;
        Ok(NIL)
    }
    /// The fields that `..base` gives move out of it.
    fn rest(&mut self, base: V, x: Def, seen: &[u32]) {
        let V::Place(n, tk) = base else { return };
        if dk(x) != d::CTOR { return; }
        let a = self.g.adts[di(x)];
        let ty = self.ty(n);
        for i in 0..a.nfields {
            let f = self.g.fields[(a.fields + i) as usize];
            if seen.iter().any(|t| if t & 63 == k::INT { t >> 6 == i } else { t >> 6 == f.name }) { continue; }
            let fty = self.field_ty(ty, a.fields + i);
            let c = self.child(n, El::Field(a.fields + i), fty);
            self.take(V::Place(c, tk), true);
        }
    }
    fn paren(&mut self) -> R<V> {
        let end = self.close_of(self.p);
        self.p += 1;
        if self.p == end {
            self.p += 1;
            return Ok(NIL);
        }
        let ns = std::mem::replace(&mut self.ns, false);
        let mut r = NIL;
        if !(self.kind() == k::HASH && self.cut(end)) { r = self.expr()?; }
        if self.p != end {
            self.take(r, false);
            self.eat(k::COMMA);
            self.list(end, false)?;
            r = NIL;
        }
        self.ns = ns;
        self.p = end + 1;
        Ok(r)
    }
    fn array(&mut self) -> R<V> {
        let end = self.close_of(self.p);
        self.p += 1;
        let ns = std::mem::replace(&mut self.ns, false);
        while self.p < end {
            if self.kind() == k::HASH && self.cut(end) { continue; }
            let v = self.expr()?;
            self.take(v, false);
            // The length is a constant.
            if self.t() == k::SEMI { break; }
            if !self.eat(k::COMMA) && self.p != end { return self.stop("an array"); }
        }
        self.ns = ns;
        self.p = end + 1;
        Ok(NIL)
    }
    /// What only the macros of the prelude have, see `mac::PRELUDE`.
    fn trap(&mut self) -> R<V> {
        self.p += 1;
        if self.kind() == k::LB {
            let end = self.close_of(self.p);
            self.p += 1;
            self.eat(odd::TRAP);
            self.format(end)?;
            return Ok(NIL);
        }
        let what = self.t() >> 6;
        self.p += 1;
        let end = self.close_of(self.p);
        self.p += 1;
        if what == 4 { self.p = end + 1; } else { self.format(end)?; }
        self.dead = true;
        Ok(NIL)
    }
    /// A text and what is put into it, up to `end`.
    fn format(&mut self, end: u32) -> R<()> {
        if self.p < end { self.p = self.g.skip_expr(self.p); }
        let ns = std::mem::replace(&mut self.ns, false);
        while self.p < end {
            if !self.eat(k::COMMA) { return self.stop("a format"); }
            if self.p == end { break; }
            if self.g.tok(self.p + 1) == k::EQ { self.p += 2; }
            let v = self.expr()?;
            self.borrow(v, Do::Ref);
        }
        let words: Vec<Jot> = self.all(end, WORD).to_vec();
        for w in words {
            self.p = w.a;
            let v = self.expr()?;
            self.borrow(v, Do::Ref);
        }
        self.ns = ns;
        self.p = end + 1;
        Ok(())
    }

    // ------------------------------------------------------------ branches
    /// Does the operand that ends before `q` end the condition or a part of it?
    fn ends_part(&self, q: u32) -> bool { matches!(self.g.tok(q) & 63, k::ANDAND | k::OROR | k::LC | k::RP | k::NTC | k::FATARROW) }
    /// If a condition in brackets starts at the cursor, maybe behind a `!`: where it ends.
    fn group(&self) -> Option<u32> {
        let q = self.p + (self.t() == k::BANG) as u32;
        let u = self.g.tok(q);
        let group = u & 63 == k::LP || u & 63 == k::NTO && matches!(self.g.tok(self.close_of(q)) >> 6, fr::EXPR | fr::EXPR21);
        (group && u >> 6 > 1).then(|| self.close_of(q) + 1)
    }
    /// A condition; goes to `no` if it does not hold.
    fn cond(&mut self, no: u32) -> R<()> { self.cond_on(None, no) }
    /// The same if its first part was read already.
    fn cond_on(&mut self, mut first: Option<V>, no: u32) -> R<()> {
        let ok = self.label();
        loop {
            let next = self.label();
            loop {
                if let Some(v) = first.take() {
                    self.take(v, false);
                    self.fork(next);
                } else { self.part(next)?; }
                if !self.eat(k::ANDAND) { break; }
            }
            if !self.eat(k::OROR) {
                self.edge(ok);
                self.start(next);
                self.jump(no);
                break;
            }
            self.jump(ok);
            self.start(next);
        }
        self.start(ok);
        Ok(())
    }
    /// One of the conditions between `&&` and `||`.
    fn part(&mut self, no: u32) -> R<()> {
        let t = self.t();
        if t == kw(s::LET) {
            self.p += 1;
            return self.let_cond(no);
        }
        let not = t == k::BANG;
        if let Some(q) = self.group().filter(|q| self.ends_part(*q)) {
            let end = q - 1;
            self.p += 1 + not as u32;
            if not {
                let yes = self.label();
                self.free(|s| s.cond(yes))?;
                self.jump(no);
                self.start(yes);
            } else { self.free(|s| s.cond(no))?; }
            if self.p != end { return self.stop("a condition"); }
            self.p += 1;
            return Ok(());
        }
        let v = self.binary(3)?;
        self.take(v, false);
        self.fork(no);
        Ok(())
    }
    /// `PATTERN = VALUE` behind a `let` in a condition.
    fn let_cond(&mut self, no: u32) -> R<()> {
        let pat = self.p;
        self.p = self.fx.pat_end(pat, k::EQ);
        let v = self.binary(3)?;
        let end = std::mem::replace(&mut self.p, pat);
        let mut l = vec![];
        self.pattern(v, &mut l)?;
        self.p = end;
        self.fork(no);
        self.bind(&l, true, true);
        Ok(())
    }
    fn if_(&mut self) -> R<V> {
        let out = self.label();
        loop {
            self.p += 1;
            let no = self.label();
            let ns = std::mem::replace(&mut self.ns, true);
            self.cond(no)?;
            self.ns = ns;
            self.block()?;
            self.jump(out);
            self.start(no);
            if !self.eat(kw(s::ELSE)) { break; }
            if self.t() != kw(s::IF) {
                self.block()?;
                break;
            }
        }
        self.join(out);
        Ok(NIL)
    }
    fn match_(&mut self) -> R<V> {
        self.p += 1;
        let ns = std::mem::replace(&mut self.ns, true);
        let v = self.expr()?;
        self.ns = false;
        if self.kind() != k::LC { return self.stop("a match"); }
        let end = self.close_of(self.p);
        self.p += 1;
        let out = self.label();
        while self.p < end {
            if self.kind() == k::HASH {
                if self.g.tok(self.p + 1) == k::BANG { self.p = crate::collect::inner(self.g, self.p).0; } else {
                    let g = self.g;
                    self.p = g.present(self.p, end, |q| g.skip_arm(q, end));
                }
                continue;
            }
            let next = self.label();
            let mut l = vec![];
            self.pattern(v, &mut l)?;
            self.fork(next);
            // A guard only looks at what is bound; it moves behind it.
            if self.eat(kw(s::IF)) {
                self.bind(&l, false, true);
                let outer = self.guard.len();
                self.guard.extend(l.iter().map(|b| b.var));
                self.cond(next)?;
                self.guard.truncate(outer);
                self.bind(&l, true, false);
            } else { self.bind(&l, true, true); }
            self.want(k::FATARROW)?;
            let start = self.p;
            let q = if self.kind() == k::LC { self.close_of(start) + 1 } else { self.fx.stmt_end(start) };
            let blk = self.fx.is_blocklike(start) && self.g.tok(q) != k::DOT;
            let v = if blk { self.primary()? } else { self.expr()? };
            self.take(v, false);
            if !self.eat(k::COMMA) && !blk && self.p != end { return self.stop("an arm"); }
            self.jump(out);
            self.start(next);
        }
        self.ns = ns;
        self.p = end + 1;
        self.dead = true;
        self.start(out);
        Ok(NIL)
    }
    fn looped(&mut self, label: u32) -> R<V> {
        let t = self.t();
        self.p += 1;
        let (mut pat, ns) = (0, self.ns);
        if t == kw(s::FOR) {
            pat = self.p;
            self.p = self.fx.pat_end(pat, kw(s::IN));
            self.ns = true;
            let v = self.expr()?;
            self.ns = ns;
            self.take(v, true);
        } else if t != kw(s::LOOP) && t != kw(s::WHILE) { return self.stop("a loop"); }
        let (head, brk) = (self.label(), self.label());
        self.join(head);
        if t != kw(s::LOOP) { self.loops.push(Loop { label, brk, cont: head }); }
        if t == kw(s::WHILE) {
            self.ns = true;
            self.cond(brk)?;
            self.ns = ns;
        } else if t == kw(s::FOR) {
            self.fork(brk);
            let end = std::mem::replace(&mut self.p, pat);
            let mut l = vec![];
            self.pattern(NIL, &mut l)?;
            self.bind(&l, true, true);
            self.p = end;
        } else { self.loops.push(Loop { label, brk, cont: head }); }
        self.block()?;
        self.loops.pop();
        self.jump(head);
        self.start(brk);
        Ok(NIL)
    }

    // ------------------------------------------------------------ blocks
    fn block(&mut self) -> R<V> {
        if self.kind() == k::NTO {
            let end = self.close_of(self.p);
            self.p += 1;
            self.block()?;
            self.p = end + 1;
            return Ok(NIL);
        }
        if self.kind() != k::LC { return self.stop("a block"); }
        let end = self.close_of(self.p);
        self.p += 1;
        self.free(|s| s.stmts(end))?;
        self.p = end + 1;
        Ok(NIL)
    }
    /// Statements up to `end`. The value at the end is taken like those before it.
    fn stmts(&mut self, end: u32) -> R<()> { self.stmts_in(end, false) }
    /// `inner`: those that a macro made. Else a call at the end without braces is an expression, as in `Fx::stmt_call`: `{ 5 } << 3` is one then.
    fn stmts_in(&mut self, end: u32, inner: bool) -> R<()> {
        let sure = std::mem::replace(&mut self.sure, false);
        while self.p < end {
            let (t, at) = (self.t(), self.p);
            if t == k::SEMI {
                self.p += 1;
                continue;
            }
            if t == k::HASH {
                self.stmt_attrs(end);
                continue;
            }
            if t == kw(s::SUPER) && self.g.tok(at + 1) == kw(s::LET) { self.p += 1; }
            if self.eat(kw(s::LET)) {
                self.let_()?;
                continue;
            }
            if self.g.item_at(at) {
                self.p = self.g.skip_item(at);
                continue;
            }
            if t & 63 == k::NTO && matches!(self.g.tok(self.close_of(at)) >> 6, fr::STMT | fr::ITEM) {
                let e = self.close_of(at);
                self.p += 1;
                self.stmts(e)?;
                self.p = e + 1;
                continue;
            }
            if t == tok(k::MACID, s::MACRO_RULES) {
                self.p = self.close_of(at + 3) + 1;
                continue;
            }
            if let Some((a, b, after)) = self.expansion() {
                let u = self.g.tok(after);
                let brace = self.g.tok(after - 1) == k::RC && u != k::DOT && u != odd::QUEST;
                if inner && after == end || u == k::SEMI || brace {
                    self.p = a;
                    self.stmts_in(b, true)?;
                    self.p = after;
                    continue;
                }
            }
            let mut last = false;
            let v = if self.fx.is_blocklike(at) {
                self.sure = t & 63 == k::LC && self.g.tok(self.close_of(at) + 1) == k::SEMI;
                let v = self.primary()?;
                if self.t() == k::DOT || self.t() == odd::QUEST {
                    // The whole is an expression after all, which is read anew.
                    self.stmt_goes_on(v, at)?
                } else {
                    last = true;
                    v
                }
            } else { self.expr()? };
            self.take(v, self.p < end || sure);
            if !last && self.p < end && self.kind() != k::HASH { self.want(k::SEMI)?; }
        }
        if self.p == end { Ok(()) } else { self.stop("the end of a block") }
    }
    /// `match x {..}.y ..`: only what can follow without an operator that needs the left side.
    fn stmt_goes_on(&mut self, v: V, at: u32) -> R<V> {
        let v = self.postfix(v, at)?;
        if self.kind() == k::SEMI || self.kind() == k::RC || self.kind() == k::NTC { return Ok(v); }
        self.stop("a statement that starts with a block")
    }
    fn stmt_attrs(&mut self, end: u32) {
        let g = self.g;
        if g.tok(self.p + 1) == k::BANG {
            self.p = crate::collect::inner(g, self.p).0;
            return;
        }
        // Before an empty statement nobody looks at them.
        let mut q = self.p;
        while g.tok(q) == k::HASH { q = self.close_of(q + 1) + 1; }
        if g.tok(q) == k::SEMI || g.tok(q) & 63 == k::NTO && matches!(g.tok(q + 1) & 63, k::SEMI | k::NTC) {
            self.p = q;
            return;
        }
        let (q, r) = crate::collect::stmt_attrs(g, self.p);
        self.p = if r & crate::collect::OFF != 0 { g.skip_stmt(q, end) } else { q };
    }
    fn let_(&mut self) -> R<()> {
        let pat = self.p;
        while !matches!(self.t(), k::EQ | k::COLON | k::SEMI) {
            if matches!(self.kind(), k::EOF | k::RC) { return self.stop("a `let`"); }
            if matches!(self.kind(), k::LP | k::LC | k::LB | k::NTO) { self.p = self.close_of(self.p); }
            self.p += 1;
        }
        let typed = self.eat(k::COLON);
        if typed { self.p = self.g.skip_ty(self.p); }
        // `Vec<Vec<T>>= ..`
        let given = self.eat(k::EQ) || typed && (self.eat(k::GE) || self.eat(k::SHREQ));
        let v = if given { self.expr()? } else { NIL };
        let mut end = self.p;
        let mut l = vec![];
        self.p = pat;
        self.pattern(v, &mut l)?;
        self.p = end;
        if self.eat(kw(s::ELSE)) {
            let (no, ok) = (self.label(), self.label());
            self.fork(no);
            self.bind(&l, true, true);
            self.jump(ok);
            self.start(no);
            self.block()?;
            self.dead = true;
            self.start(ok);
            end = self.p;
        } else if given {
            // With its type written, a `&mut` is borrowed again.
            if typed { for b in &mut l { if b.mode == 0 && self.mutref(b.ty) { b.mode = MOVED_ON; } } }
            self.bind(&l, true, true);
        } else { for b in &l { self.push(b.tk, Do::Live, b.var); } }
        self.p = end;
        self.want(k::SEMI)
    }

    // ------------------------------------------------------------ patterns
    /// The names of a pattern are bound: `take`: what they bind is used; `set`: they begin.
    fn bind(&mut self, l: &[Bound], take: bool, set: bool) {
        if take { for b in l {
            if b.from == NONE { continue; }
            if self.ty(b.from) == t::NEVER {
                self.take(V::Place(b.from, b.tk), false);
                continue;
            }
            let what = match b.mode {
                REF => Do::Ref,
                MUTREF => Do::Mut,
                MOVED_ON => {
                    self.take(V::Place(b.from, b.tk), false);
                    continue;
                }
                _ => if self.moves(b.ty) { Do::Move } else { Do::Copy },
            };
            self.act(b.tk, what, b.from);
        } }
        if set { for b in l { self.push(b.tk, Do::Let, b.var); } }
    }
    /// Reads a pattern for `v`, with alternatives. Tests of the value are statements at once; `l` gets what it binds.
    fn pattern(&mut self, v: V, l: &mut Vec<Bound>) -> R<()> {
        // Where a name is written matters, but of a value that is moved whole it is that of the value.
        // Of a value without a place its type says what may be done with its parts.
        let v = match v { V::Val(ty) if ty != NONE => self.placed(v, self.p), v => v };
        let n = match v { V::Place(n, _) => n, _ => NONE };
        if let V::Place(_, tk) = v { self.on = tk; }
        let first = l.len();
        self.alts(n, l)?;
        if let V::Place(n, tk) = v { for b in &mut l[first..] { if b.from == n && b.mode == 0 { b.tk = tk; } } }
        Ok(())
    }
    fn alts(&mut self, n: u32, l: &mut Vec<Bound>) -> R<()> {
        self.eat(k::OR);
        let first = l.len();
        self.pat(n, l)?;
        while self.eat(k::OR) {
            let mut m = vec![];
            self.pat(n, &mut m)?;
            for b in m {
                // The same name in another alternative is the same variable.
                let name = |tk: u32| self.g.tok(tk) >> 6;
                let old = l[first..].iter().find(|x| name(self.decl(x.var)) == name(self.decl(b.var))).map(|x| x.var);
                let Some(var) = old else { return self.stop("a name that not all alternatives bind") };
                self.vars.insert(self.decl(b.var), var);
                if !l[first..].iter().any(|x| x.var == var && x.from == b.from) { l.push(Bound { var, ..b }); }
            }
        }
        Ok(())
    }
    /// Where a variable is bound.
    fn decl(&self, var: u32) -> u32 { if let El::Var(t) = self.nodes[var as usize].el { t } else { 0 } }
    /// The value behind references, as the default binding modes have it.
    fn strip(&mut self, mut n: u32) -> u32 {
        while n != NONE && self.pointer(self.ty(n)) {
            let t = self.g.deref(self.ty(n)).1;
            n = self.child(n, El::Deref, t);
        }
        n
    }
    /// The value is tested: that is said of where it is written.
    fn look(&mut self, n: u32, what: Do) { if n != NONE { self.act(self.on, what, n); } }
    fn sub(&mut self, n: u32, el: El, ty: Ty) -> u32 { if n == NONE { NONE } else { self.child(n, el, ty) } }
    fn pat(&mut self, n: u32, l: &mut Vec<Bound>) -> R<()> {
        let t = self.t();
        match t & 63 {
            k::KW if t == kw(s::UNDERSCORE) => {
                self.p += 1;
                Ok(())
            }
            k::KW if t == kw(s::REF) || t == kw(s::MUT) => {
                self.p += 1;
                self.eat(kw(s::MUT));
                self.name(n, l)
            }
            k::IDENT | k::KW if self.note(self.p, BINDS).is_some() => self.name(n, l),
            k::AND | k::ANDAND => {
                self.p += 1;
                self.eat(kw(s::MUT));
                let mut n = n;
                for _ in 0..1 + (t == k::ANDAND) as u32 {
                    if n == NONE { break; }
                    let t = self.inner(self.ty(n)).unwrap_or(NONE);
                    n = self.child(n, El::Deref, t);
                }
                self.pat(n, l)
            }
            k::LP => self.tuple_pat(n, l),
            k::LB => self.slice_pat(n, l),
            k::NTO if matches!(self.g.tok(self.close_of(self.p)) >> 6, fr::PAT | fr::PATP) => {
                let end = self.close_of(self.p);
                self.p += 1;
                self.alts(n, l)?;
                if self.p != end { return self.stop("a fragment"); }
                self.p += 1;
                Ok(())
            }
            _ => {
                if let Some((a, b, after)) = self.expansion() {
                    self.p = a;
                    self.alts(n, l)?;
                    if self.p != b { return self.stop("an expansion"); }
                    self.p = after;
                    return Ok(());
                }
                if let Some(x) = self.note(self.p, PATH) { if dk(x.a) != d::CONST { return self.path_pat(n, x, l); } }
                // A constant, a literal or a range.
                let n = self.strip(n);
                self.look(n, Do::Copy);
                self.p = self.g.skip_pat(self.p);
                Ok(())
            }
        }
    }
    fn name(&mut self, n: u32, l: &mut Vec<Bound>) -> R<()> {
        let tk = self.p;
        self.p += 1;
        let notes = self.all(tk, BINDS);
        let Some(first) = notes.first().copied() else { return self.stop("a name without a note") };
        let mode = notes.iter().map(|x| x.b).find(|b| *b != 0).unwrap_or(0);
        let id = self.gr.id;
        let var = self.var(tk, id);
        let n = if n == NONE && mode == 0 && self.t() == k::AT {
            // `a @ (b, c)` of a value without a name
            let ty = self.full(first.a);
            let n = self.node(NONE, El::Value, ty, id);
            self.push(tk, Do::Let, n);
            n
        } else { n };
        // One that is bound through a reference stands behind it.
        let from = if mode == 0 || n == NONE { n } else { self.walk_to(n, self.full(first.a)) };
        // What is within is bound first.
        if self.eat(k::AT) { self.pat(n, l)?; }
        l.push(Bound { tk, from, mode, ty: self.full(first.a), var });
        Ok(())
    }
    /// Of type `r`, a reference, is the one to `n` or to what is behind it.
    fn walk_to(&mut self, n: u32, r: Ty) -> u32 {
        if !self.pointer(r) { return n; }
        let to = self.g.deref(r).1;
        let mut i = n;
        while self.ty(i) != to {
            if !self.pointer(self.ty(i)) { return n; }
            let t = self.g.deref(self.ty(i)).1;
            i = self.child(i, El::Deref, t);
        }
        i
    }
    /// A `..` at the cursor: its tokens, or 0.
    fn rest_at(&mut self) -> u32 {
        if matches!(self.kind(), k::DOT2 | k::NTO) { return self.fx.rest_at(self.p, false); }
        let Some((mut a, mut b, after)) = self.expansion() else { return 0 };
        loop {
            if self.g.tok(a) & 63 == k::NTO && self.close_of(a) + 1 == b { (a, b) = (a + 1, b - 1); continue; }
            let Some(m) = self.note(a, MACRO) else { break };
            (a, b) = (m.a, m.b);
        }
        if self.g.tok(a) == k::DOT2 && a + 1 == b { after - self.p } else { 0 }
    }
    /// How many patterns there are from the cursor to `end`.
    fn count(&self, end: u32) -> u32 { self.fx.parts(end).into_iter().filter(|x| self.g.tok(x.0) != k::HASH).count() as u32 }
    fn comma(&mut self, end: u32) -> R<()> { if self.eat(k::COMMA) || self.p == end { Ok(()) } else { self.stop("a pattern") } }
    fn tuple_pat(&mut self, n: u32, l: &mut Vec<Bound>) -> R<()> {
        let end = self.close_of(self.p);
        self.p += 1;
        if self.p < end && (!matches!(self.kind(), k::DOT2 | k::NTO) || self.rest_at() == 0) && !self.fx.has_comma(self.p, end) {
            self.alts(n, l)?;
            if self.p != end { return self.stop("a pattern"); }
            self.p += 1;
            return Ok(());
        }
        let n = self.strip(n);
        let parts = if n == NONE || self.ty(n) == NONE { None } else if let Tk::Tuple(a, m) = self.g.tys[self.ty(n) as usize] { Some((a, m)) } else { None };
        let mut i = 0;
        while self.p < end {
            let r = self.rest_at();
            if r != 0 {
                self.p += r;
                self.comma(end)?;
                let left = self.fx_count(end);
                i = parts.map_or(i + 1000, |x| x.1.saturating_sub(left));
                continue;
            }
            let ty = parts.filter(|x| i < x.1).map_or(NONE, |x| self.g.tylist[(x.0 + i) as usize]);
            let c = self.sub(n, El::Field(PART | i), ty);
            self.alts(c, l)?;
            self.comma(end)?;
            i += 1;
        }
        self.p = end + 1;
        Ok(())
    }
    fn fx_count(&mut self, end: u32) -> u32 {
        self.fx.p = self.p;
        self.count(end)
    }
    fn slice_pat(&mut self, n: u32, l: &mut Vec<Bound>) -> R<()> {
        let end = self.close_of(self.p);
        self.p += 1;
        let n = self.strip(n);
        // Elements of an array are counted from the start.
        let len = if n == NONE || self.ty(n) == NONE { None } else if let Tk::Array(_, m) = self.g.tys[self.ty(n) as usize] { Some(m).filter(|m| *m < 1 << 16) } else { None };
        // An element may be a reference, which the pattern looks through.
        let elem = if n == NONE || self.ty(n) == NONE { NONE } else if let Tk::Array(e, _) | Tk::Slice(e) = self.g.tys[self.ty(n) as usize] { e } else { NONE };
        let mut i = 0;
        let mut back = false;
        while self.p < end {
            let r = self.rest_at();
            if r != 0 {
                self.p += r;
                self.comma(end)?;
                i = self.fx_count(end);
                if let Some(m) = len { i = m.saturating_sub(i); } else { back = true; }
                continue;
            }
            let mut q = self.p;
            while self.g.tok(q) == kw(s::REF) || self.g.tok(q) == kw(s::MUT) { q += 1; }
            let run = self.g.tok(q + 1) == k::AT && self.g.tok(q + 2) == k::DOT2;
            if run {
                let from = l.len();
                self.rest_name(l, n)?;
                self.comma(end)?;
                let left = self.fx_count(end);
                let Some(m) = len else {
                    (i, back) = (left, true);
                    continue;
                };
                let b = l.pop().unwrap();
                for j in i..m.saturating_sub(left) {
                    let c = self.child(n, El::At(j << 1), elem);
                    l.push(Bound { from: c, ..b });
                }
                if l.len() == from { l.push(Bound { from: NONE, ..b }); }
                i = m.saturating_sub(left);
                continue;
            }
            let c = self.sub(n, El::At(i << 1 | back as u32), elem);
            self.alts(c, l)?;
            self.comma(end)?;
            if back { i -= 1; } else { i += 1; }
        }
        self.p = end + 1;
        Ok(())
    }
    /// `name @ ..`, maybe with `ref` or `mut`.
    fn rest_name(&mut self, l: &mut Vec<Bound>, n: u32) -> R<()> {
        while self.t() == kw(s::REF) || self.t() == kw(s::MUT) { self.p += 1; }
        if self.note(self.p, BINDS).is_none() || self.g.tok(self.p + 1) != k::AT { return self.stop("a slice pattern"); }
        let c = self.sub(n, El::At(NONE), NONE);
        let tk = self.p;
        self.p = tk + 3;
        let notes = self.all(tk, BINDS);
        let (ty, mode) = (notes[0].a, notes.iter().map(|x| x.b).find(|b| *b != 0).unwrap_or(0));
        let id = self.gr.id;
        let (ty, var) = (self.full(ty), self.var(tk, id));
        l.push(Bound { tk, from: c, mode, ty, var });
        Ok(())
    }
    /// `Path`, `Path(..)` or `Path { .. }` for a struct or variant.
    fn path_pat(&mut self, n: u32, x: Jot, l: &mut Vec<Bound>) -> R<()> {
        let n = self.strip(n);
        let (fields, m, many) = if dk(x.a) == d::VARIANT {
            let v = &self.g.variants[di(x.a)];
            (v.fields, v.nfields, self.g.adts[v.adt as usize].nvariants > 1)
        } else {
            let a = &self.g.adts[di(x.a)];
            (a.fields, a.nfields, false)
        };
        if many { self.look(n, Do::Look); }
        self.p = x.b;
        if self.kind() != k::LP && self.kind() != k::LC { return Ok(()); }
        let (names, end) = (self.kind() == k::LC, self.close_of(self.p));
        self.p += 1;
        let ty = if n == NONE { NONE } else { self.ty(n) };
        let mut i = 0;
        while self.p < end {
            if self.kind() == k::HASH && self.cut(end) { continue; }
            let r = self.rest_at();
            if r != 0 {
                self.p += r;
                if names { break; }
                self.comma(end)?;
                i = m.saturating_sub(self.fx_count(end));
                continue;
            }
            if names {
                let mut q = self.p;
                while self.g.tok(q) == kw(s::REF) || self.g.tok(q) == kw(s::MUT) { q += 1; }
                let t = self.g.tok(q);
                let found = if t & 63 == k::INT { Some(t >> 6) } else { self.g.fields.slice(fields as usize, m as usize).iter().position(|f| f.name == t >> 6).map(|x| x as u32) };
                let Some(f) = found else { return self.stop("a field of a pattern") };
                if self.g.tok(q + 1) == k::COLON { self.p = q + 2; }
                i = f;
            }
            if i >= m { return self.stop("a field of a pattern"); }
            let fty = self.field_ty(ty, fields + i);
            let c = self.sub(n, El::Field(fields + i), fty);
            self.alts(c, l)?;
            self.comma(end)?;
            i += 1;
        }
        self.p = end + 1;
        Ok(())
    }

    // ------------------------------------------------------------ closures
    fn closure(&mut self) -> R<V> {
        let tk = self.p;
        self.eat(kw(s::CONST));
        if self.eat(kw(s::STATIC)) { return self.stop("a coroutine"); }
        self.eat(kw(s::ASYNC));
        let mv = self.eat(kw(s::MOVE));
        self.graphs += 1;
        let gr = Graph { id: self.graphs, blocks: vec![Block { start: 0, end: NONE, seen: true }], ..Default::default() };
        let old = (std::mem::replace(&mut self.gr, gr), std::mem::take(&mut self.cur), std::mem::take(&mut self.dead), std::mem::take(&mut self.loops));
        if self.kind() == k::LC { self.block()?; } else {
            self.params()?;
            let v = if self.eat(k::ARROW) { self.p = self.g.skip_ty(self.p); self.block()? } else { self.expr()? };
            self.take(v, false);
        }
        self.close();
        let mut gr = std::mem::replace(&mut self.gr, old.0);
        (self.cur, self.dead, self.loops) = (old.1, old.2, old.3);
        gr.mv = mv;
        let kind = gr.sts.iter().filter(|x| self.nodes[self.nodes[x.node as usize].root as usize].own < gr.id).map(|x| match x.what { Do::Move => 1, Do::Mut | Do::Set => 2, _ => 3 }).min().unwrap_or(3);
        self.clos.push((tk, kind));
        self.capture(&gr, tk, mv);
        self.done.push(gr);
        Ok(NIL)
    }
    fn params(&mut self) -> R<()> {
        if self.half == self.p || !self.eat(k::OROR) {
            if self.half == self.p { self.p += 1; } else { self.want(k::OR)?; }
            let mut l = vec![];
            while !self.eat(k::OR) {
                if self.t() == k::OROR {
                    self.half = self.p;
                    break;
                }
                if self.kind() == k::HASH {
                    let (q, r) = crate::collect::attrs(self.g, self.p);
                    if r & crate::collect::OFF != 0 { return self.stop("a parameter that is cut out"); }
                    self.p = q;
                }
                self.pat(NONE, &mut l)?;
                if self.eat(k::COLON) { self.p = self.g.skip_ty(self.p); }
                if !self.eat(k::COMMA) && self.t() != k::OR && self.t() != k::OROR { return self.stop("the parameters of a closure"); }
            }
            self.bind(&l, true, true);
        }
        Ok(())
    }
    /// What the closure with graph `gr` captures is used where it stands, at `tk`: rustc's rules since 2021.
    fn capture(&mut self, gr: &Graph, tk: u32, mv: bool) {
        let whole = self.g.edition_of(tk) < "2021";
        // Place, and how: 0 by reference, 1 by one to change it, 2 by value.
        let mut l: Vec<(u32, u8)> = vec![];
        for x in &gr.sts {
            let root = &self.nodes[self.nodes[x.node as usize].root as usize];
            if !matches!(root.el, El::Var(_)) || root.own >= gr.id { continue; }
            let how = match x.what { Do::Let | Do::Live => continue, _ if mv => 2, Do::Move => 2, Do::Mut | Do::Set => 1, _ => 0 };
            let n = self.captured(x.node, how == 2, whole);
            match l.iter_mut().find(|y| y.0 == n) { Some(y) => y.1 = y.1.max(how), None => l.push((n, how)) }
        }
        let all = l.clone();
        for &(n, how) in &all {
            // A place within another one that is captured goes with that.
            let mut up = self.nodes[n as usize].par;
            while up != NONE && !all.iter().any(|y| y.0 == up) { up = self.nodes[up as usize].par; }
            if up != NONE { let y = l.iter_mut().find(|y| y.0 == up).unwrap(); y.1 = y.1.max(how); }
        }
        for (n, how) in l {
            let mut up = self.nodes[n as usize].par;
            while up != NONE && !all.iter().any(|y| y.0 == up) { up = self.nodes[up as usize].par; }
            if up != NONE { continue; }
            let what = match how { 0 => Do::Ref, 1 => Do::Mut, _ => if self.moves(self.ty(n)) { Do::Move } else { Do::Copy } };
            if self.dead { continue; }
            // A change behind a `&` is an error where the closure is, not in it.
            if what == Do::Mut && self.nodes[self.nodes[n as usize].root as usize].own >= self.gr.id {
                if let Some(why) = self.frozen(n).filter(|x| self.nodes[*x as usize].el == El::Deref) {
                    let mut top = n;
                    while self.nodes[top as usize].el != El::Deref { top = self.nodes[top as usize].par; }
                    let m = format!("cannot borrow `{}` as mutable, as it is behind {}", self.name_of(top), self.behind(why));
                    self.early.push((tk, m, NONE));
                }
            }
            self.gr.sts.push(St { tk, what, node: n, clo: true });
        }
    }
    /// As much of the way to `n` as a closure captures.
    fn captured(&self, n: u32, value: bool, whole: bool) -> u32 {
        let mut way = vec![n];
        while self.nodes[*way.last().unwrap() as usize].par != NONE { way.push(self.nodes[*way.last().unwrap() as usize].par); }
        way.reverse();
        if whole { return way[0]; }
        // Nothing moves out of what has a `Drop`; it can be copied from there.
        let moves = value && self.moves(self.ty(n));
        for w in way.windows(2) {
            let (up, x) = (&self.nodes[w[0] as usize], &self.nodes[w[1] as usize]);
            let ends = match x.el {
                El::Deref => value || self.pointer(up.ty) && self.g.deref(up.ty).0 > MUTREF,
                El::Field(f) if f & PART == 0 && up.ty != NONE && mods(up.ty) == 0 => self.g.adt(up.ty).is_some_and(|a| a.kind == 3 || a.repr & crate::attr::UNION != 0 || a.drop != 0 && moves || a.repr & crate::attr::PACKED != 0),
                El::Field(_) => false,
                _ => true,
            };
            if ends { return w[0]; }
        }
        n
    }
}
/// `Loop::label` of a `try` block.
const TRY: u32 = NONE - 1;
/// `Bound::mode` of a `&mut` that is borrowed again.
const MOVED_ON: u32 = 100;
