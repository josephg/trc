//! Items in bodies. A block with items is a module without a name, in which names are looked up before those in the
//! module around it.
use super::*;
use crate::{lex::*, load::X0, side::Context};

/// A body, or a block that is a constant in a type, which may have items in it.
#[derive(Clone, Copy)]
pub struct Body {
    /// The `{`, or for a constant the token in front of its value.
    pub open: u32,
    /// Behind the last token.
    pub end: u32,
    /// The fn of the piece that it is the body of.
    pub of: Option<FnId>,
}
/// A call in a body that was expanded to find the items it makes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Made {
    pub call: u32,
    pub first: u32,
    pub end: u32,
}
impl From<Made> for (u32, u32, u32) {
    /// As `Shared::made` has it.
    fn from(made: Made) -> Self {
        (made.call, made.first, made.end)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum StatementIs {
    Item,
    /// `macro_rules!`
    Macro,
    /// A call that may make items.
    Call,
}
/// A statement that matters for items.
#[derive(Clone, Copy)]
struct Statement {
    /// The `{` around it. `None`: it is what an expansion begins with.
    block: Option<u32>,
    at: u32,
    is: StatementIs,
}

/// The piece that is being read, to find it again when a `mod x;` has ended its chunk, or an item that waits the piece.
#[derive(Clone, Copy)]
struct PieceAt {
    chunks: usize,
    pieces: usize,
}

impl Collect<'_> {
    /// Notes the body from `open` to the cursor, if there may be items in it. `of`: the fn that it is of.
    #[inline]
    pub(super) fn body(&mut self, open: u32, of: Option<FnId>) {
        let mut tokens = self.g.toks.part(open as usize + 1, (self.p - open).saturating_sub(1) as usize);
        if !self.in_chunk() || tokens.any(itemlike) {
            self.note_body(Body { open, end: self.p, of });
        }
    }
    #[cold]
    #[inline(never)]
    fn note_body(&mut self, body: Body) {
        let (g, in_chunk) = (self.g, self.in_chunk());
        if (body.open + 1..body.end).any(|q| g.item_kw(q) || !in_chunk && makes_items(g, q)) {
            self.bodies.push(body);
        }
    }
    /// The same for blocks that are constants in types, in the tokens from `start` to the cursor: `[u8; { .. }]`,
    /// `A<{ .. }>`. (Discriminants are bodies.)
    #[inline]
    pub(super) fn blocks_in_types(&mut self, start: u32) {
        let kind = |q: u32| self.g.tok(q).kind();
        let may_be = |q: u32| kind(q) == k::LC && matches!(kind(q - 1), k::SEMI | k::EQ | k::LT | k::COMMA);
        if (start + 1..self.p).any(may_be) {
            self.note_blocks_in_types(start);
        }
    }
    #[cold]
    #[inline(never)]
    fn note_blocks_in_types(&mut self, start: u32) {
        let end = self.p;
        self.p = start + 1;
        while self.p < end {
            if self.at_block_in_type() {
                let open = self.p;
                self.skip_group();
                self.body(open, None);
            } else {
                self.p += 1;
            }
        }
        self.p = end;
    }
    fn at_block_in_type(&self) -> bool {
        self.t().kind() == k::LC
            && match self.g.tok(self.p - 1).kind() {
                k::SEMI | k::EQ | k::LT => true,
                // `where T: X, {` is no argument.
                k::COMMA => {
                    let behind = self.g.tok(self.p + self.t().payload() + 1).kind();
                    matches!(behind, k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ)
                }
                _ => false,
            }
    }

    /// Lists the items in the bodies of the item just read.
    #[cold]
    #[inline(never)]
    pub(super) fn items_in_bodies(&mut self) {
        let (module, after) = (self.m, self.p);
        let piece = PieceAt { chunks: self.chunk_lengths().ended, pieces: self.done.len() };
        for body in std::mem::take(&mut self.bodies) {
            let statements = self.statements(body.open, body.end, false);
            if statements.iter().all(|x| x.is == StatementIs::Macro) {
                continue;
            }
            if let Some(f) = body.of {
                self.piece_at(piece).fns[f.row()].marks.add(FnMark::HasItems);
            }
            self.read_statements(&statements, false);
        }
        if self.chunk_lengths().ended == piece.chunks {
            self.m = module;
        }
        self.p = after;
    }
    fn piece_at(&mut self, at: PieceAt) -> &mut Piece {
        if let Walks::Chunk(walk) = &mut self.what {
            if let Some(chunk) = walk.ended.get_mut(at.chunks) {
                return &mut chunk.pieces[at.pieces];
            }
        }
        self.done.get_mut(at.pieces).unwrap_or(&mut self.found)
    }
    /// Lists the items in the expansion `first..end` of a call in a body. Are there some?
    fn items_in_expansion(&mut self, first: u32, end: u32) -> bool {
        let mut statements = self.statements(first, end, true);
        // Macros that an expansion defines are seen by the calls behind it, which may make items.
        let only_macros = statements.iter().all(|x| x.is == StatementIs::Macro);
        if only_macros {
            statements.retain(|x| x.block.is_none());
            if statements.is_empty() {
                return false;
            }
        }
        let made = self.hole().now.made.len();
        let has_items = only_macros || statements.iter().any(|x| x.is == StatementIs::Item);
        self.read_statements(&statements, true);
        has_items || self.hole().now.made.len() > made
    }
    /// Reads the items in `statements`, which are in the order of the source.
    fn read_statements(&mut self, statements: &[Statement], in_expansion: bool) {
        /// A block being read: its `}`, and the module around it.
        struct Open {
            end: u32,
            around: ModuleRef,
        }
        let g = self.g;
        let mut open: Vec<Open> = vec![];
        let mut blocks: Vec<u32> = statements.iter().filter_map(|x| x.block).collect();
        blocks.sort_unstable();
        blocks.dedup();
        let mut blocks = blocks.into_iter().peekable();
        let mut rest = statements.iter().peekable();
        if in_expansion {
            self.note_uses(None, statements);
        }
        loop {
            let at = rest.peek().map(|x| x.at).into_iter().chain(blocks.peek().copied()).min();
            while let Some(block) = open.pop_if(|block| at.is_none_or(|at| block.end < at)) {
                // A chunk may have ended in it, and then modules have other numbers.
                self.m = if self.in_chunk() {
                    self.outer(self.m)
                } else {
                    block.around
                };
                self.leave_module(block.end + 1);
            }
            let Some(at) = at else { return };
            if blocks.next_if_eq(&at).is_some() {
                open.push(Open { end: at + g.tok(at).payload(), around: self.m });
                self.enter_block(at, statements);
                continue;
            }
            if rest.next().unwrap().is == StatementIs::Call {
                self.call_in_body(at);
                continue;
            }
            self.p = at;
            let around = self.m;
            if in_expansion && g.mac.decls.peek() && open.is_empty() {
                if let Some(writer) = scribe_of(g, at) {
                    self.m = self.veiled(writer);
                    self.whole_item(at);
                    self.m = around;
                    continue;
                }
            }
            self.whole_item(at);
        }
    }
    /// Makes the block at `at` a module, and goes into it.
    fn enter_block(&mut self, at: u32, statements: &[Statement]) {
        let (id, ty) = self.new_module(Module { block: true, parent: self.m.in_row(), tok: at, ..Default::default() });
        self.name_block(at, ty, at);
        self.m = id;
        if !self.in_chunk() {
            self.note_uses(Some(at), statements);
        }
        self.enter_module(false);
    }
    /// Blocks are found by a number of theirs, `key`, in module 0.
    fn name_block(&mut self, key: u32, ty: Def, tok: u32) {
        self.found.names.push(Name {
            module: ModuleRef::TOP,
            sym: BLOCK | key,
            ty,
            val: Def::NONE,
            vis: VisRef::EVERYWHERE,
            tok,
        });
    }
    /// The module for items of a block that a `macro` has named itself, which wrote the context `writer`: only what it
    /// wrote there sees them.
    #[cold]
    fn veiled(&mut self, writer: Context) -> ModuleRef {
        let is_it = |n: &&Name| n.module == ModuleRef::TOP && n.sym == BLOCK | writer.0;
        if let Some(n) = self.found.names.iter().rev().find(is_it) {
            return ModuleRef::of(ModId::of(n.ty));
        }
        let parent = self.m.in_row();
        let (id, ty) =
            self.new_module(Module { block: true, veiled: true, parent, tok: writer.0, ..Default::default() });
        self.name_block(writer.0, ty, writer.0);
        id
    }
    /// The call of a macro at `p` in a body: the items in what it makes.
    fn call_in_body(&mut self, p: u32) {
        let g = self.g;
        let is_last = g.mac.last.load(Relaxed);
        let x = self.expander();
        // What reads the body says that there is none. In the first round no import is there yet, so that nobody knows.
        let call = x.find(p);
        let Some(m) = &call.found else {
            self.hole().now.is_unsure |= p >= X0 || !g.mac.entered.load(Relaxed);
            return;
        };
        // The walk in order.rs has not come there yet.
        if x.held(&call) || !is_last && x.hides(m, call.name, p) {
            self.hole().now.is_unsure = true;
            return;
        }
        // Macros in the name of a file: those that are not known yet, by an import, are when the body is read, which
        // takes an expression.
        let is_file = m.native == Native::Include;
        let is_foreign =
            |q: &u32| g.tok(*q).kind() == k::MACID && !(s::STRINGIFY..=s::OPTION_ENV).contains(&g.tok(*q).payload());
        let mut args = call.open..call.open + g.tok(call.open).payload();
        if is_file && args.any(|q| is_foreign(&q) && x.find(q).found.is_none()) {
            return;
        }
        x.wants_expr = is_file;
        let Expansion { first, end, after } = x.call(p);
        x.wants_expr = false;
        x.depth += 1;
        self.log_scope(first);
        let now = &mut self.hole().now;
        let made = now.made.len();
        now.made.push(Made { call: p, first, end });
        let has_items = if now.rest.is_some() {
            self.within(end, |c| c.items_in_expansion(first, end))
        } else {
            self.items_in_expansion(first, end)
        };
        let walk = self.hole();
        if !has_items {
            walk.now.made.truncate(made);
        }
        walk.x.depth -= 1;
        self.log_scope(after);
    }

    /// The statements at `from..end` that matter for items: a body with its `{`, or an expansion, which may begin with
    /// one. In the walk of a chunk calls are noted in `ChunkWalk::calls`.
    fn statements(&mut self, from: u32, end: u32, is_expansion: bool) -> Vec<Statement> {
        let g = self.g;
        let (mut found, mut open, mut q) = (vec![], vec![], from);
        // Behind the `#![..]` of a block.
        let mut inside = None;
        while q < end {
            while open.pop_if(|o| *o + g.tok(*o).payload() <= q).is_some() {}
            let block = open.last().copied();
            let starts = if q == from {
                is_expansion
            } else {
                matches!(g.tok(q - 1).kind(), k::LC | k::RC | k::SEMI) || inside == Some(q)
            };
            if starts && (is_expansion || block.is_some()) {
                let mut start = q;
                while g.tok(start) == k::HASH && g.tok(start + 1).kind() == k::LB {
                    start += g.tok(start + 1).payload() + 2;
                }
                if g.item_at(start) && !(q == from && fn_type(g, start)) {
                    found.push(Statement { block, at: q, is: StatementIs::Item });
                    q = g.skip_item(start);
                    continue;
                }
                if g.tok(start) == tok(k::MACID, s::MACRO_RULES) {
                    found.push(Statement { block, at: q, is: StatementIs::Macro });
                }
            }
            let t = g.tok(q);
            if t == k::HASH {
                if let Some(behind) = cut_out(g, q, end) {
                    q = behind;
                    continue;
                }
            }
            if t.kind() == k::MACID && g.tok(q + 1) == k::BANG {
                if t.payload() != s::MACRO_RULES && may_make_items(g, q) {
                    match &mut self.what {
                        Walks::Chunk(walk) => walk.calls.push(q),
                        Walks::Hole(_) => found.push(Statement { block, at: call_start(g, q), is: StatementIs::Call }),
                    }
                }
                q = call_group(g, q);
                if opens(g.tok(q)) {
                    q += g.tok(q).payload();
                }
            } else if t.kind() == k::LC {
                open.push(q);
                while g.tok(q + 1) == k::HASH && g.tok(q + 2) == k::BANG && g.tok(q + 3).kind() == k::LB {
                    q += g.tok(q + 3).payload() + 3;
                    inside = Some(q + 1);
                }
            }
            q += 1;
        }
        found
    }
    /// Macros that a `use` in `block` names, or that are defined there, may make items there.
    fn note_uses(&mut self, block: Option<u32>, statements: &[Statement]) {
        let (g, module) = (self.g, self.m.settled());
        let x = &mut self.hole().x;
        let items = statements
            .iter()
            .filter(|x| x.block == block && x.is == StatementIs::Item)
            .map(|x| x.at);
        // A path may begin with what a `use` further down names.
        let uses = items.clone().filter(|at| g.tok(*at) == kw(s::USE));
        if uses.clone().count() > 1 {
            let before = x.uses.len();
            for at in uses {
                x.note_use(module, at + 1);
            }
            let noted = x.uses.split_off(before);
            x.uses.extend(noted.into_iter().filter(NotedUse::is_module));
        }
        for at in items {
            let q = behind_attributes(g, at);
            if g.tok(q) == kw(s::USE) {
                x.note_use(module, q + 1);
            }
            // Those that a `macro` in it defines. It is defined once more with the other items.
            if g.tok(q) == kw(s::MACRO) {
                let Definition { name, open, .. } = decl(g, q);
                let m = define(g, name, open, DefinedIn::Module(module), x.depth);
                g.mac.decls.put(true);
                let id = g.mac.add(Box::leak(Box::new(m)));
                x.uses
                    .push(NotedUse { block: module, brings: Brings::Macro(name), def: mkdef(d::MACRO, id) });
            }
        }
    }
}

/// Is `unsafe extern "C" fn(..)` at `q`, a type?
fn fn_type(g: &G, mut q: u32) -> bool {
    while matches!(g.tok(q), x if x == kw(s::UNSAFE) || x == kw(s::EXTERN) || x.kind() == k::STR) {
        q += 1;
    }
    g.tok(q) == kw(s::FN) && g.tok(q + 1).kind() == k::LP
}
/// What `G::scribe` says of the name of the item at `q`, if it defines one that is no macro. A `use` counts if all of
/// it is of one context.
#[cold]
fn scribe_of(g: &G, q: u32) -> Option<Context> {
    let mut q = behind_attributes(g, q);
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q).kind() == k::LP {
            q += g.tok(q).payload() + 1;
        }
    }
    loop {
        let t = g.tok(q);
        // Words that may stand in front of `trait` and of a name.
        let is_word = t == tok(k::IDENT, s::AUTO) || t == UNI;
        match t.kind() {
            k::IDENT if !is_word => return g.scribe(q),
            k::IDENT | k::STR => {}
            k::KW => match t.payload() {
                s::USE => return scribe_of_use(g, q),
                s::UNDERSCORE | s::IMPL | s::MACRO | s::CRATE => return None,
                _ => {}
            },
            _ => return None,
        }
        q += 1;
    }
}
fn scribe_of_use(g: &G, mut q: u32) -> Option<Context> {
    let writer = g.scribe(q)?;
    while g.tok(q) != k::SEMI {
        q += 1;
        if g.scribe(q) != Some(writer) || g.tok(q) == kw(s::UNDERSCORE) {
            return None;
        }
    }
    Some(writer)
}
