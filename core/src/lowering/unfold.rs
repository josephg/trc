//! The text of a body for the new reader: its tokens with all macros expanded and without what a `cfg` cuts out.
//!
//! Each call stands for what it makes: for statements where it is one, else within invisible brackets, so that
//! `m!() * 2` multiplies all of it. What a macro wrote itself has a mark, by which the reader keeps its variables apart
//! from others of the same name. `panic!` and the like, which today's reader knows itself, become the calls of core
//! that rustc makes of them.
use super::flatten::Format;
use super::*;
use crate::door::tokens::Marks;
use crate::itemattrs;
use crate::mac::{self, Expansion, X};
use derust_body::token::{Kind, Text, NO_MARK};
use std::ops::Range;

/// What stands behind the mark of a `panic!` of std, and of one in an `assert!`: see `PRELUDE`.
const STD_PANIC: u32 = 5;
const ASSERTED: u32 = 6;

/// What stands between two brackets, or what a macro made.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Around {
    /// `{ .. }`, a block, or the like of it.
    Braces,
    /// What a call that is a statement has made, up to its end.
    Statements,
    /// The arms of a `match`.
    Arms,
    Other,
}

/// Whose text it is.
#[derive(Clone, Copy)]
pub(super) struct Of {
    pub body: derust_body::items::BodyId,
    pub module: ModId,
    /// The block that is all of a fn's body: its items are known by the scope of the body itself.
    pub open: Option<u32>,
    /// A constant or a `const fn`.
    pub is_const: bool,
}

pub(super) struct Unfolder<'a, 'g> {
    pub(super) g: &'g G,
    pub(super) x: &'a mut X<'g>,
    pub(super) whose: Of,
    pub(super) text: &'a mut Text,
    /// By the number that the text has for them.
    pub(super) assemblies: &'a mut Vec<assembly::Assembly>,
    marks: Marks,
    /// The `format_args!` that are arguments of what is being written.
    pub(super) formats: Vec<Format>,
    /// How often a `cfg` has cut something out.
    cuts: u32,
    /// The text of a declaration: attributes in it say nothing to the reader.
    in_declaration: bool,
}

/// Whether a token of a declaration goes to the reader as it is: nothing is cut out or expanded there, and none becomes
/// two.
fn stands_for_itself(token: u32) -> bool {
    let is_other = matches!(
        token.kind(),
        k::HASH | k::NTO | k::MACID | k::LC | k::RC | k::GE | k::SHREQ | k::FLOAT | k::DOT2
    );
    !is_other && token != odd::TRAP && token != tok(k::IDENT, s::BUILTIN)
}
/// The same of all tokens of a body: it has no items, macros and attributes. What it says too often is only slower.
fn stand_for_themselves(tokens: impl Iterator<Item = u32>) -> bool {
    let (mut before, mut has_let, mut has_sign) = (k::EOF, false, false);
    for token in tokens {
        let is_plain = match token.kind() {
            k::HASH | k::NTO | k::MACID => false,
            // `t.0.1`, `...`
            k::FLOAT => before != k::DOT,
            k::DOT if token == half::DOT => before.kind() != k::DOT2,
            // `let a: S<T>= b`
            k::GE | k::SHREQ => {
                has_sign = true;
                true
            }
            k::KW => match token.payload() {
                s::LET => {
                    has_let = true;
                    true
                }
                s::PUB | s::ENUM | s::FN | s::IMPL | s::MOD | s::STRUCT | s::TRAIT | s::TYPE | s::USE => false,
                s::EXTERN | s::STATIC | s::CONST | s::MACRO | s::ASYNC => false,
                // `match await {`: who looks for the arms says what is wrong.
                s::AWAIT => before == k::DOT,
                _ => true,
            },
            k::IDENT => !matches!(token.payload(), s::AUTO | s::UNION | s::GEN | s::BUILTIN),
            _ => token != odd::TRAP,
        };
        // `unsafe` before anything but a block.
        if !is_plain || before == kw(s::UNSAFE) && token.kind() != k::LC {
            return false;
        }
        before = token
    }
    !(has_let && has_sign)
}
impl<'a, 'g> Unfolder<'a, 'g> {
    /// Fills `text` with the tokens in `of`, those of the body, and those of the patterns of its parameters.
    pub(super) fn unfold(
        g: &'g G,
        x: &'a mut X<'g>,
        whose: Of,
        of: Range<u32>,
        params: impl Iterator<Item = Range<u32>>,
        text: &'a mut Text,
        assemblies: &'a mut Vec<assembly::Assembly>,
    ) -> Result<(), NotTaken> {
        assemblies.clear();
        text.params.clear();
        text.toks.clear();
        text.expansions.clear();
        text.scopes.clear();
        text.toks.reserve(of.len());
        (x.module, x.live) = (whose.module, 0);
        let mut unfolder = Unfolder {
            g,
            x,
            whose,
            text,
            assemblies,
            marks: Marks::default(),
            formats: vec![],
            cuts: 0,
            in_declaration: false,
        };
        for param in params {
            if param.is_empty() {
                unfolder.sign(kw(s::UNDERSCORE), param.start)
            }
            unfolder.tokens(param, Around::Other)?;
            unfolder.sign(k::EOF, 0);
        }
        std::mem::swap(&mut unfolder.text.toks, &mut unfolder.text.params);
        if of.end <= crate::load::X0 && stand_for_themselves(g.toks_at(of.start, of.end)) {
            unfolder.text.toks.extend(g.toks_at(of.start, of.end), of.start);
            return Ok(());
        }
        unfolder.tokens(of, Around::Other)?;
        Ok(())
    }

    /// The same for a declaration. Attributes in its lists are gone, with what they cut out, and in `T: Into<U>=V` the
    /// end of the arguments and the sign are two tokens.
    pub(super) fn declaration(
        g: &'g G,
        expander: &mut Option<X<'g>>,
        module: ModId,
        of: Range<u32>,
        text: &mut Text,
    ) -> Result<(), NotTaken> {
        // Nearly always nothing in it is more than it seems.
        if of.end <= crate::load::X0 && g.toks_at(of.start, of.end).all(stands_for_itself) {
            text.toks.extend(g.toks_at(of.start, of.end), of.start);
            return Ok(());
        }
        // One that gives back the rest of its piece: there are thousands of declarations, of a few tokens each.
        let mut x = expander.take().unwrap_or_else(|| X::of_evaluator(g));
        (x.module, x.live) = (module, 0);
        // It has no blocks but those of constants, whose items are found by their own bodies.
        let whose = Of { body: derust_body::items::BodyId(0), module, open: None, is_const: false };
        let mut assemblies = vec![];
        let mut unfolder = Unfolder {
            g,
            x: &mut x,
            whose,
            text,
            assemblies: &mut assemblies,
            marks: Marks::default(),
            formats: vec![],
            cuts: 0,
            in_declaration: true,
        };
        // All between such places goes in one piece: a macro may be called by a path.
        let (mut from, mut q) = (of.start, of.start);
        while q < of.end {
            let token = g.tok(q);
            let in_params = q > of.start && g.tok(q - 1).kind() == k::LP;
            let behind = match token.kind() {
                k::HASH if !in_params => {
                    unfolder.tokens(from..q, Around::Other)?;
                    g.generic_attrs(q)
                }
                k::GE | k::SHREQ => {
                    unfolder.tokens(from..q, Around::Other)?;
                    unfolder.sign(if token.kind() == k::GE { k::GT } else { k::SHR }, q);
                    unfolder.sign(k::EQ, q);
                    q + 1
                }
                _ => {
                    q = g.behind_tree(q);
                    continue;
                }
            };
            (from, q) = (behind, behind);
        }
        unfolder.tokens(from..q.min(of.end).max(from), Around::Other)?;
        if !x.is_used() {
            *expander = Some(x)
        }
        Ok(())
    }

    /// A token that stands for something at `at`.
    fn sign(&mut self, token: u32, at: u32) {
        self.text.toks.push(token, at, NO_MARK);
    }
    /// Is there a comma in the text from `from` on that is in no brackets?
    fn has_comma(&self, from: usize) -> bool {
        let mut depth = 0;
        self.text.toks.kinds(from..self.text.toks.len()).any(|kind| {
            depth += i32::from(kind.is_open()) - i32::from(kind.is_close());
            depth == 0 && kind == Kind::Comma
        })
    }
    fn last(&self) -> Option<Kind> {
        self.text.toks.last_kind()
    }

    pub(super) fn tokens(&mut self, of: Range<u32>, around: Around) -> Result<(), NotTaken> {
        let g = self.g;
        let from = self.text.toks.len();
        // How long the text was when a `;` was put behind a call that has none. It goes again if nothing follows.
        let mut added = None;
        // Between a `let` and its `=`: how many `<` are open.
        let mut angles: Option<i32> = None;
        // Where the arms of the last `match` begin.
        let mut arms = None;
        let mut q = of.start;
        while q < of.end {
            let token = g.tok(q);
            let is_start = self.is_statement(from, around);
            if is_start && matches!(token.kind(), k::KW | k::IDENT) && g.item_at(q) {
                // Whoever reads the item expands what is in it.
                let end = g.skip_stmt(q, of.end);
                g.tokens_for_body(&(q..end), &mut self.text.toks);
                if q > of.start && g.tok(q - 1).kind() == k::RB {
                    self.macros_of_derives(q)
                }
                q = end;
                continue;
            }
            match (token.kind(), &mut angles) {
                (k::KW, _) if token == kw(s::LET) => angles = Some(0),
                (_, None) => {}
                (k::LT, Some(open)) => *open += 1,
                (k::SHL, Some(open)) => *open += 2,
                (k::GT, Some(open)) => *open -= 1,
                (k::SHR, Some(open)) => *open -= 2,
                (k::EQ, Some(0)) | (k::SEMI, _) => angles = None,
                // `let a: S<T>= b`: here the sign is two.
                (k::GE, Some(1)) | (k::SHREQ, Some(2)) => {
                    self.sign(if token.kind() == k::GE { k::GT } else { k::SHR }, q);
                    self.sign(k::EQ, q);
                    angles = None;
                    q += 1;
                    continue;
                }
                _ => {}
            }
            q = match token.kind() {
                k::HASH => {
                    let is_start = self.is_statement(from, around);
                    self.attribute(q, of.end, around, is_start)
                }
                k::NTO => {
                    let is_start = self.is_statement(from, around);
                    self.fragment(q, is_start)?
                }
                _ if token == tok(k::MACID, s::MACRO_RULES) => {
                    let (live, after) = self.x.local(q, self.text.toks.len() as u32, 0);
                    self.x.live = live;
                    after
                }
                k::MACID if mac::is_bracket(g.tok(q + 2)) => {
                    let start = mac::call_start(g, q).max(of.start);
                    self.text.toks.truncate(self.text.toks.len() - (q - start) as usize);
                    let is_start = self.is_statement(from, around);
                    self.call(start, &of, around, is_start, &mut added)?
                }
                k::LC => {
                    let end = q + token.payload();
                    let before = (self.x.module, self.x.live);
                    if let Some(module) = g.block_at(q) {
                        self.x.module = module;
                        // Those of the body itself are known by its own scope.
                        if self.whose.open != Some(q) {
                            self.text
                                .scopes
                                .push((self.text.toks.len() as u32, g.scope_of_block(self.whose.body, module)))
                        }
                    }
                    self.sign(k::LC, q);
                    let inner = if arms == Some(q) { Around::Arms } else { Around::Braces };
                    self.tokens(q + 1..end, inner)?;
                    self.sign(k::RC, end);
                    (self.x.module, self.x.live) = before;
                    end + 1
                }
                k::LP | k::LB => {
                    let end = q + token.payload();
                    let (before, cuts) = (self.x.live, self.cuts);
                    g.token_for_body(q, of.end, NO_MARK, &mut self.text.toks);
                    let inside = self.text.toks.len();
                    self.tokens(q + 1..end, Around::Other)?;
                    // `(#[cfg(..)] 1, 2)` is a tuple of one then, and no `2` in brackets.
                    if self.cuts > cuts && token.kind() == k::LP && self.text.toks.len() > inside {
                        let mut parts = std::iter::successors(Some(q + 1), |at| Some(g.behind_tree(*at)));
                        let was_list = parts.by_ref().take_while(|at| *at < end).any(|at| g.tok(at) == k::COMMA);
                        if was_list && !self.has_comma(inside) {
                            self.sign(k::COMMA, end)
                        }
                    }
                    g.token_for_body(end, of.end, NO_MARK, &mut self.text.toks);
                    self.x.live = before;
                    end + 1
                }
                _ if token == kw(s::MATCH) => {
                    arms = Some(g.skip_scrutinee(q + 1));
                    g.token_for_body(q, of.end, NO_MARK, &mut self.text.toks)
                }
                _ if token == odd::TRAP => self.known(q)?,
                _ if token == tok(k::IDENT, s::BUILTIN) && g.tok(q + 1) == k::HASH => {
                    if matches!(g.name(g.tok(q + 2).payload()), "asm" | "naked_asm" | "global_asm") {
                        q = self.assembly(q + 2)?;
                        continue;
                    }
                    // `builtin # offset_of(..)` is a macro for the reader. It names those that it lacks.
                    self.sign(tok(k::IDENT, g.tok(q + 2).payload()), q);
                    self.sign(k::BANG, q);
                    let after = g.behind_tree(q + 3);
                    self.tokens(q + 3..after, Around::Other)?;
                    after
                }
                _ => {
                    let Unfolder { x, marks, text, .. } = self;
                    let mark = if q >= crate::load::X0 {
                        marks.of(g, g.ctx(q), &mut text.expansions, &mut |context| {
                            let defined = x.local_of(context).and_then(|number| x.locals.get(number as usize));
                            defined.map(|local| local.undo)
                        })
                    } else {
                        NO_MARK
                    };
                    g.token_for_body(q, of.end, mark, &mut text.toks)
                }
            };
        }
        if added == Some(self.text.toks.len()) {
            self.text.toks.truncate(self.text.toks.len() - 1);
        }
        Ok(())
    }
    /// A derive in front of the item at `q` may have written a `macro_rules!`, which is seen behind the item: the crate
    /// `proc-macro-hack` lives by that. Where the items were collected, its text was put into the scope at `q`.
    fn macros_of_derives(&mut self, q: u32) {
        let g = self.g;
        let around = self.x.scope_around(self.whose.open.unwrap_or(q));
        let new = g.scope_at(q).entries(g).take_while(|(scope, _)| *scope != around);
        let defined: Vec<u32> = new.filter_map(|(_, entry)| Some(g.mac_of(entry.defines()?.1).open)).collect();
        for open in defined.into_iter().rev() {
            // `macro_rules! name {`
            let (live, _) = self.x.local(open - 3, self.text.toks.len() as u32, 0);
            self.x.live = live
        }
    }
    /// Does a statement begin here, `from` being where what is `around` began?
    fn is_statement(&self, from: usize, around: Around) -> bool {
        !matches!(around, Around::Other | Around::Arms)
            && (self.text.toks.len() == from || matches!(self.last(), Some(Kind::Semi | Kind::CloseBrace)))
    }
    /// The attribute at `q`: where to go on. One that may mean more than what lints say stays, as something that the
    /// reader lacks.
    fn attribute(&mut self, q: u32, end: u32, around: Around, is_start: bool) -> u32 {
        let g = self.g;
        // Whether the condition is one that the crate knows is a lint, also if it does not hold.
        if g.mine(q) && g.is_cfg(q) && g.tok(q + 3).kind() == k::LP && !self.in_declaration {
            g.cfg(&mut (q + 4));
        }
        let cut = match around {
            Around::Arms => itemattrs::cut_from(g, q).map(|arm| g.skip_arm(arm, end)),
            // Commas don't end a statement: `#[cfg(..)] |a, b| a;`.
            _ if is_start && let Some(statement) = itemattrs::cut_from(g, q) => {
                // One that is no Rust is cut as far as it seems to go, and today's reader has the words for it.
                guard(|| g.skip_stmt(statement, end))
                    .ok()
                    .or_else(|| itemattrs::cut_out(g, q, end))
            }
            _ => itemattrs::cut_out(g, q, end),
        };
        if let Some(behind) = cut {
            self.cuts += 1;
            return behind;
        }
        let Some(behind) = g.behind_attribute(q) else {
            self.sign(k::HASH, q);
            return q + 1;
        };
        let mut item = behind;
        while let Some(next) = g.behind_attribute(item) {
            item = next;
        }
        if !self.in_declaration && g.tok(q + 1).kind() != k::BANG && !g.old.making {
            self.belongs(q, item);
        }
        // Those of an item are the business of who reads that.
        if self.in_declaration || g.item_at(item) || g.is_for_lints(q) || g.is_cfg(q) {
            return behind;
        }
        if g.tok(q + 1).kind() != k::BANG && self.is_told_in_body(q, item, is_start) {
            return behind;
        }
        self.sign(
            if g.is_coroutine_mark(q) {
                odd::COROUTINE
            } else {
                k::HASH
            },
            q,
        );
        behind
    }
    /// An attribute of the language that has no business within a body, before the token at `behind`: rustc refuses it
    /// or, for some, only warns. `false`: it may mean something there.
    fn is_told_in_body(&self, q: u32, behind: u32, is_start: bool) -> bool {
        let g = self.g;
        let name = g.name(g.tok(q + 2).payload());
        let first = g.tok(behind);
        let is_closure = first == k::OR || first == k::OROR || first == kw(s::MOVE) || first == kw(s::STATIC);
        let of = match () {
            _ if is_closure => "closures",
            _ if is_start && self.belongs_to_statement(behind) => "statements",
            _ => "expressions",
        };
        let refuse = || -> bool { CompileError::new(q + 2, format!("the `{name}` attribute cannot be used on {of}")).raise() };
        // rustc: `ALLOWED_TARGETS` of each, in `rustc_attr_parsing`.
        match name {
            "deprecated" | "link" | "link_name" | "link_section" | "macro_export" | "must_use" => true,
            "cold" | "no_mangle" => !is_closure || name == "no_mangle" && refuse(),
            "target_feature" if of == "statements" => true,
            "track_caller" if is_closure => {
                if g.feature("closure_track_caller") {
                    return false;
                }
                CompileError::new(q, "`#[track_caller]` on closures is currently unstable").with_code(658).raise()
            }
            "coverage" | "inline" | "optimize" | "sanitize" if is_closure => false,
            "target_feature" if is_closure && g.feature("target_feature_11") => false,
            "allow_internal_unsafe" | "allow_internal_unstable" | "collapse_debuginfo" | "coverage" | "inline"
            | "link_ordinal" | "linkage" | "naked" | "no_link" | "non_exhaustive" | "optimize" | "sanitize"
            | "target_feature" | "thread_local" | "track_caller" => refuse(),
            _ => false,
        }
    }
    /// `let`, or an expression that a `;` ends.
    fn belongs_to_statement(&self, first: u32) -> bool {
        self.g.tok(first) == kw(s::LET)
    }
    /// The attributes from `q` on stand before the token at `behind`: that must be something which may have some.
    fn belongs(&self, q: u32, behind: u32) {
        let g = self.g;
        let msg = match g.tok(behind).kind() {
            // `#[allow(unused)] $s;` with a statement that is empty is right.
            k::SEMI if q >= crate::load::X0 => return,
            k::SEMI | k::RC => "expected statement after outer attribute",
            k::RP | k::RB => "expected expression, found the end of a list",
            // The features of another crate, whose generic fn this may be, are its own.
            _ if g.own(q) && matches!(self.last(), Some(Kind::Eq | Kind::FatArrow)) && !g.feature("stmt_expr_attributes") => {
                CompileError::new(q, "attributes on expressions are experimental").with_code(658).raise()
            }
            _ => return,
        };
        crate::fail::syntax(q, msg)
    }
    /// What a macro got as `$x:expr` or the like, in the invisible brackets at `q`.
    fn fragment(&mut self, q: u32, is_start: bool) -> Result<u32, NotTaken> {
        let g = self.g;
        let end = q + g.tok(q).payload();
        let inner = q + 1..end;
        let is_literal = inner.len() == 1 && mac::literal(g.tok(q + 1));
        match g.fragment_at(q) {
            // `$body` alone is a statement like the block that it is.
            kind if is_start && kind.is_expr() && g.is_block(inner.start, inner.end) => {
                self.tokens(inner, Around::Other)?
            }
            mac::Fragment::Ty if g.tok(end + 1) == k::PATH => {
                self.sign(k::LT, q);
                self.tokens(inner, Around::Other)?;
                self.sign(k::GT, end);
            }
            // A literal of two tokens is `-3`: `$x.abs()` is of all of it.
            kind if !is_literal
                && (kind.is_expr() || kind.is_pat() || matches!(kind, mac::Fragment::Ty | mac::Fragment::Literal)) =>
            {
                self.sign(k::NTO, q);
                self.tokens(inner, Around::Other)?;
                self.sign(k::NTC, end);
            }
            mac::Fragment::Stmt if is_start => self.tokens(inner, Around::Statements)?,
            _ => self.tokens(inner, Around::Other)?,
        }
        Ok(end + 1)
    }
    /// The call at `q`: where to go on.
    fn call(
        &mut self,
        q: u32,
        of: &Range<u32>,
        around: Around,
        is_start: bool,
        added: &mut Option<usize>,
    ) -> Result<u32, NotTaken> {
        let g = self.g;
        let Expansion { first, end, after } = self.x.call(q);
        let next = if after < of.end { g.tok(after) } else { k::EOF };
        let has_braces = g.tok(after - 1).kind() == k::RC;
        let is_statement = is_start
            && (next == k::SEMI
                || after == of.end && (has_braces || around == Around::Statements)
                || has_braces && next != k::DOT && next != odd::QUEST && next != k::FATARROW);
        self.x.depth += 1;
        if !is_statement {
            let cuts = self.cuts;
            self.sign(k::NTO, q);
            let from = self.text.toks.len();
            self.tokens(first..end, Around::Other)?;
            if self.text.toks.len() == from && self.cuts > cuts {
                // An element that a `cfg` in the macro has cut out.
                self.text.toks.truncate(self.text.toks.len() - 1);
                self.x.depth -= 1;
                return Ok(after + (next == k::COMMA) as u32);
            }
            // `m!()` may be a value although the macro has a `;` behind it.
            if self.text.toks.len() > from && self.last() == Some(Kind::Semi) {
                self.text.toks.truncate(self.text.toks.len() - 1);
            }
            self.sign(k::NTC, q);
        } else {
            let from = self.text.toks.len();
            self.tokens(first..end, Around::Statements)?;
            let made = self.text.toks.len() > from;
            if made && after < of.end && next != k::SEMI && self.last() != Some(Kind::Semi) {
                self.sign(k::SEMI, q);
                *added = Some(self.text.toks.len());
            }
        }
        self.x.depth -= 1;
        Ok(after)
    }

    /// `~0 (..)` and the like at `q`, what `PRELUDE` has for macros that the compiler knows itself: where to go on.
    fn known(&mut self, q: u32) -> Result<u32, NotTaken> {
        let g = self.g;
        let open = if g.tok(q + 1).kind() == k::LB { q + 1 } else { q + 2 };
        let after = g.behind_tree(open);
        let args = open + 1..after - 1;
        if open == q + 1 {
            let line = g.tok(args.start) == odd::TRAP;
            self.format_args(q, args.start + line as u32..args.end, "", line)?;
            return Ok(after);
        }
        if self.in_declaration && g.tok(q + 1).payload() == 8 {
            self.sign(odd::PATTERN, q);
            self.sign(k::LP, open);
            self.tokens(args, Around::Other)?;
            self.sign(k::RP, after - 1);
            return Ok(after);
        }
        const ENTERED: &str = "internal error: entered unreachable code";
        match g.tok(q + 1).payload() {
            0 | STD_PANIC | ASSERTED if args.is_empty() => self.panic(q, "explicit panic"),
            1 if args.is_empty() => self.panic(q, ENTERED),
            what @ (0 | 1 | STD_PANIC | ASSERTED) => {
                // Until 2018 a message alone is no format string, and may be any value.
                if g.edition_of(args.start) < "2021" && mac::arguments(g, args.start, args.end).len() == 1 {
                    self.old_panic(q, args, what)?;
                    return Ok(after);
                }
                // As rustc has it for constants, which can't format anything else.
                if let Some(shown) = self.shown_alone(args.clone()).filter(|_| what != 1) {
                    self.path_in_core(q, &["panicking", "panic_display"]);
                    self.sign(k::LP, q);
                    self.lent(q, shown)?;
                    self.sign(k::RP, q);
                    return Ok(after);
                }
                self.path_in_core(q, &["panicking", "panic_fmt"]);
                self.sign(k::LP, q);
                let front = if what == 1 {
                    format!("{ENTERED}: ")
                } else {
                    String::new()
                };
                self.format_args(q, args, &front, false)?;
                self.sign(k::RP, q);
            }
            4 => {
                let mut text = "assertion failed: ".to_string();
                let args = g.within_fragments(args);
                g.write_text(args.start, args.end, &mut text);
                self.panic(q, &text);
            }
            _ => {
                self.sign(tok(k::IDENT, s::BUILTIN), q);
                self.sign(k::BANG, q);
                self.sign(k::LP, q);
                self.sign(k::RP, q);
            }
        }
        Ok(after)
    }
    /// `panic!(message)` or `unreachable!(message)` until edition 2018.
    fn old_panic(&mut self, q: u32, arg: Range<u32>, what: u32) -> Result<(), NotTaken> {
        let g = self.g;
        let is_entered = what == 1;
        if !is_entered && self.is_text(arg.start) {
            let mut text = vec![];
            self.x.piece(arg.start, false, &mut text);
            self.panic(q, &String::from_utf8_lossy(&text));
            return Ok(());
        }
        // An `assert!` calls the `panic!` that every module has.
        let is_of_std = what == STD_PANIC || what == ASSERTED && !g.feat(Feature::NoStd);
        let has_std = is_of_std && g.real_std("rt", "begin_panic", 1).is_some();
        if is_entered {
            self.path_in_core(q, &["panicking", "unreachable_display"]);
        } else if has_std && !self.whose.is_const {
            self.sign(k::PATH, q);
            self.path_in(s::STD, q, &["rt", "begin_panic"]);
        } else {
            self.path_in_core(q, &["panicking", "panic_str_2015"]);
        }
        self.sign(k::LP, q);
        if is_entered {
            self.lent(q, arg)?;
        } else {
            self.tokens(arg, Around::Other)?;
        }
        self.sign(k::RP, q);
        Ok(())
    }
    /// A reference to all of this expression, as `&(x as i32)`.
    fn lent(&mut self, q: u32, of: Range<u32>) -> Result<(), NotTaken> {
        self.sign(k::AND, q);
        self.sign(k::NTO, q);
        self.tokens(of, Around::Other)?;
        self.sign(k::NTC, q);
        Ok(())
    }
    /// The `x` of `"{}", x`.
    fn shown_alone(&self, args: Range<u32>) -> Option<Range<u32>> {
        let g = self.g;
        let token = g.tok(args.start);
        let is_it = token.kind() == k::STR && crate::lex::str_bytes(g.lit(token.payload()), 0) == b"{}";
        if !is_it || g.tok(args.start + 1) != k::COMMA {
            return None;
        }
        match &mac::arguments(g, args.start + 2, args.end)[..] {
            // `name = x` is no expression alone.
            [one] if g.tok(one.start + 1) != k::EQ => Some(one.clone()),
            _ => None,
        }
    }
    /// Is what starts at `q` a string literal, or a macro that gives one?
    fn is_text(&self, mut q: u32) -> bool {
        let g = self.g;
        while g.tok(q).kind() == k::NTO {
            q += 1;
        }
        let token = g.tok(q);
        match token.kind() {
            k::STR => !matches!(g.tok(q + 1).kind(), k::DOT | k::LB),
            k::MACID => {
                let of_text = ["concat", "stringify", "include_str", "env", "file", "module_path"];
                of_text.contains(&g.name(token.payload()))
            }
            _ => false,
        }
    }
    fn panic(&mut self, q: u32, text: &str) {
        self.path_in_core(q, &["panicking", "panic"]);
        self.sign(k::LP, q);
        self.string(q, text);
        self.sign(k::RP, q);
    }
    fn string(&mut self, q: u32, text: &str) {
        self.sign(tok(k::STR, self.g.new_str(text.as_bytes())), q);
    }
    fn path_in_core(&mut self, q: u32, path: &[&str]) {
        self.path_in(self.g.crates[0].dollar, q, path)
    }
    fn path_in(&mut self, root: u32, q: u32, path: &[&str]) {
        let g = self.g;
        self.sign(tok(k::IDENT, root), q);
        for part in path {
            let sym = g.syms.find(part).expect("the library has this name");
            self.sign(k::PATH, q);
            self.sign(tok(k::IDENT, sym), q);
        }
    }
    /// `format_args!` with these arguments and `front` before its text; `line`: a line feed behind it. The reader gets
    /// it with a text that names arguments only by their numbers.
    fn format_args(&mut self, q: u32, args: Range<u32>, front: &str, line: bool) -> Result<(), NotTaken> {
        let g = self.g;
        let mut text = front.as_bytes().to_vec();
        let mut at = args.start;
        if !args.is_empty() {
            at = self.x.piece(at, false, &mut text);
        }
        let mut given = vec![];
        let mut names = vec![];
        if at < args.end {
            if g.tok(at) != k::COMMA {
                crate::fail::syntax(at, "expected `,`");
            }
            given = mac::arguments(g, at + 1, args.end);
        }
        let starts: Vec<u32> = given.iter().map(|arg| arg.start).collect();
        for (n, arg) in given.iter_mut().enumerate() {
            let is_name = matches!(g.tok(arg.start).kind(), k::IDENT | k::KW) && g.tok(arg.start + 1) == k::EQ;
            if is_name {
                names.push((g.name(g.tok(arg.start).payload()).to_string(), n));
                arg.start += 2;
            } else if !names.is_empty() {
                fail(arg.start, "positional arguments cannot follow named arguments");
            }
        }
        if line {
            text.push(b'\n');
        }
        let numbered = fmtc::numbered(g, args.start, &text, names, &starts);
        let whole = self.text.toks.len();
        self.sign(tok(k::IDENT, g.syms.find("format_args").expect("core has this name")), q);
        self.sign(k::BANG, q);
        self.sign(k::LP, q);
        let from = self.text.toks.len();
        self.string(q, &numbered.text);
        let mut parts = vec![];
        let captured = numbered.captured.iter().map(|name| {
            let (first, end) = self.x.word(args.start, name);
            first..end
        });
        for arg in given.into_iter().chain(captured.collect::<Vec<_>>()) {
            self.sign(k::COMMA, q);
            let start = self.text.toks.len();
            self.tokens(arg, Around::Other)?;
            parts.push(start..self.text.toks.len());
        }
        if let Some(text) = self.flattened(&numbered.text, &mut parts) {
            let before = self.text.toks.split_off(from);
            let was = parts.clone();
            self.string(q, &text);
            for part in &mut parts {
                self.sign(k::COMMA, q);
                let start = self.text.toks.len();
                self.text.toks.extend_from(&before, part.start - from..part.end - from);
                *part = start..self.text.toks.len();
            }
            // Blocks and macros in the arguments are known by the number of their token.
            let moved = |at: &mut u32| {
                let of = was.iter().zip(&parts).find(|(was, _)| was.contains(&(*at as usize)));
                if let Some((was, is)) = of {
                    *at = *at - was.start as u32 + is.start as u32
                }
            };
            self.text
                .scopes
                .iter_mut()
                .rev()
                .map(|scope| &mut scope.0)
                .take_while(|at| **at as usize >= from)
                .for_each(moved);
            self.text
                .expansions
                .iter_mut()
                .filter_map(|of| of.defined_at.as_mut())
                .for_each(moved);
        }
        self.sign(k::RP, q);
        // Those within it can't be asked for any longer.
        self.formats.retain(|format| format.whole.start < whole);
        self.formats.push(Format { whole: whole..self.text.toks.len(), args: parts });
        Ok(())
    }
}
