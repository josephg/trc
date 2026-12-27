//! The trail of a body, for the borrow checker: what the main pass does with places, in the order in which it happens,
//! and where ways part and meet. `graph.rs` makes a graph of it, on which `borrowck.rs` checks the rules. The main pass
//! writes only if `Fx::tl_on` is set.
use super::{loans::Way, *};
use crate::lex::Token;

/// What happens. An operand that nobody said more about is `Use`d.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K {
    /// The value of a place is taken, or only looked at. `Test`: by a pattern.
    Use,
    Look,
    Test,
    Ref,
    Mut,
    /// A place gets a value; `Change`: made from the old one.
    Set,
    Change,
    /// A variable begins, with a value or without; a parameter does.
    Let,
    Unset,
    Param,
    /// A pattern gives the variable `node` what is at the place `ty`. `x`: the binding mode, and `OF_PARAM`.
    Bind,
    /// The place `node` is taken apart by the patterns that follow.
    Scrut,
    /// There is a value of type `ty`: if that has none, nothing goes on from here.
    Ends,
    /// Nothing goes on from here. `x`: this is a `return`.
    Stop,
    /// Here one of several conditions may fail: what comes after it has not happened then.
    Fails,
    /// After the left side of `&&` (`x` is 2) or `||`, and after the right one; `!` of one of them.
    Logic,
    LogicEnd,
    Not,
    /// Two ways, after a condition that began at the event `ty`; `x`: only its parts can fail, not its end. `While`:
    /// the second one leaves the loop.
    If,
    While,
    /// A `match`; the `else` of a `let`.
    Match,
    Else,
    /// The next way begins, the last one ended.
    Arm,
    Join,
    /// Before the first alternative of a pattern, between them, and after the last one.
    Alts,
    Alt,
    AltEnd,
    /// A guard begins, of the `match` that is event `ty`, and ends as `If` says. `node`: its `Trail::holds`.
    Guard,
    GuardEnd,
    /// The places from `node` on begin in it.
    Loop,
    /// `x`: a loop that ends by itself.
    Back,
    /// A block with a label.
    Block,
    Exit,
    /// To the end or the head of what is number `node` of those that can be left.
    /// `x`: at the end of a block with a label, whose values without a name live on.
    Break,
    Continue,
    /// Perhaps to the end of that: a `?` in a `try` block.
    May,
    /// `x`: 1 with `move`, or `OF_ASYNC`. Its results go to the place `ty`.
    Closure,
    /// It is the value `node`, of type `ty`.
    ClosureEnd,
    /// The value `ty` goes to the place `node` (`x`: by a cast), or out of the fn if that is `NONE`; a pointer `node`
    /// to the place `ty` is made; `Trail::calls[node]`.
    Give,
    Lend,
    Call,
    /// The type at the token `ty` was written for the place `node`.
    Told,
    /// The value `node` is one that the iterator `ty` gives, or with `x` 1 the future `ty`. `HOLDS`: it holds the
    /// pointer `ty`.
    Item,
    /// A block ends: the variables among the places from `node` to `ty`. `x`: a statement, and the values in
    /// `Trail::brief` from .. to.
    Dead,
    /// Taken back.
    Nothing,
}
use K::*;
pub const OF_PARAM: u8 = 64;
/// `x` of the `Closure` that is the body of an `async` closure.
pub const OF_ASYNC: u8 = 2;
/// `Ev::x` of an `Item` that is what `format_args!` gives, and of the next ones for the same value.
pub const HOLDS: u8 = 2;
pub const HOLDS_TOO: u8 = 3;
/// `Ev::x` of the `Give` of a `yield`.
pub const YIELDS: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Ev {
    pub k: K,
    pub x: u8,
    pub tk: u32,
    pub node: u32,
    pub ty: u32,
}

/// A step from a place to one in it, or where a place starts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum El {
    /// The variable bound at a token.
    Var(u32),
    /// `static mut`, and one that is not, of that name.
    Static,
    Frozen(u32),
    /// A value without a name that a pattern takes apart, and any other.
    Value,
    Temp,
    Deref,
    /// What `Deref::deref` or `Index::index` lead to.
    Over,
    /// A field by its global index, or `PART | i` of a tuple.
    Field(u32),
    Index,
    /// An element that a slice pattern names: `2 * i` from the start, or `2 * i + 1` from the end. Of a slice there are
    /// at least so many elements where the pattern matches.
    At(u32, u32),
    /// Those that `x @ ..` stands for in an array of known length: number of a range in `Trail::ranges`. It has
    /// elements in common with others.
    Rest(u32),
    /// The same in a slice: from which element to which from the end, in `Trail::ranges`.
    Tail(u32),
}
/// `Ev::x` of `K::Item`: the place `node` is a pointer to the fn of the call before, which gives `ty`.
pub const REIFIED: u8 = 4;
/// So many places in another one are looked at one by one.
const FEW: u32 = 16;
/// A field of a tuple.
pub const PART: u32 = 1 << 31;

/// A place. Those in it are its children.
#[derive(Clone, Copy)]
pub struct Place {
    pub par: u32,
    pub el: El,
    /// The type, or `NONE` if it was not said.
    pub ty: Ty,
    pub root: u32,
    pub child: u32,
    pub next: u32,
    /// Of a variable: the closure it belongs to, 0 is the body itself.
    pub own: u32,
    /// Is it behind an own `Deref` or `Index`?
    pub over: bool,
    /// Of a variable: something in it is borrowed.
    pub lent: bool,
    /// What is known of the way to it, see `Maker::types`.
    pub way: u8,
}
/// It can be moved out of: what it is in are variables, fields, elements of arrays that patterns name, and boxes.
pub const MINE: u8 = 1;
/// It is in a union, not behind a pointer in that.
pub const UNION: u8 = 2;
/// Of a variable: it may be without a value somewhere in the graph that is checked.
pub const LATE: u8 = 4;
/// Of a variable: something was moved out of it, or it began without a value.
pub const GONE: u8 = 8;
/// It is one of `Trail::brief`.
pub const PASSING: u8 = 16;
/// There are lifetimes in its type; or there may be some that are not said, see `calm::OPEN`.
pub const LIVING: u8 = 64;
pub const OPENS: u8 = 128;
/// Of such a value while the trail is written: it has ended on all ways.
const ENDED: u8 = 32;
/// Of one while the trail is written: it has been in `Trail::longer`. `Maker::types` writes `way` anew.
const LASTS: u8 = 64;

/// An operand of which nobody has said what is done with it.
#[derive(Clone, Copy)]
pub struct Pend {
    pub tk: u32,
    pub node: u32,
    pub ty: Ty,
}
/// A call of the fn `f`, whose types are from `gv` on in `Fx::ltl`: its arguments and its result, as places. Without
/// `f` it is one of the value that is the first argument.
#[derive(Clone, Copy)]
pub struct Called {
    pub f: Option<FnId>,
    pub gv: u32,
    /// From where to where they are in `Trail::args`.
    pub args: (u32, u32),
    pub to: u32,
    /// The `<` of its `::<..>`, or of the type before its name, if that names lifetimes, or that type if it is a `Self`
    /// with lifetimes, else 0.
    pub said: u32,
}
/// What the patterns are for that are read: a place, and where it is written.
#[derive(Clone, Copy, Default)]
pub struct Sc {
    pub node: u32,
    tk: u32,
    param: bool,
}

/// See `Trail::asked`: no token of a type.
pub const ALONE: u32 = 1;

#[derive(Default)]
pub struct Trail {
    pub l: Vec<Ev>,
    /// How many there were in `brief` before the `let` whose `else` comes now.
    pub let_from: Option<u32>,
    pub nodes: Vec<Place>,
    /// Of places with many others in them: which those are.
    wide: std::collections::HashMap<u32, std::collections::HashMap<El, Vec<u32>>>,
    /// The elements from .. to of each `El::Rest`.
    pub ranges: Vec<(u32, u32)>,
    /// Those places.
    pub rests: Vec<u32>,
    /// Variables of `super let`: they do not end with their block.
    pub kept: Vec<u32>,
    /// Constants that a pattern takes apart: a pointer to one lives for ever.
    pub forever: Vec<u32>,
    /// Values without a name to which a pointer was made, and which end with their statement.
    pub brief: Vec<u32>,
    /// Where each further `let` of the conditions that are read began: how much `Fx::undo` and `brief` had.
    pub chained: Vec<(usize, u32)>,
    /// Places of an own `Index`, and from which event to which its index is read.
    pub within: Vec<(u32, u32, u32)>,
    /// The same of elements of arrays and slices.
    pub bounded: Vec<(u32, u32, u32)>,
    /// Of each `a @ pattern` the first event of the pattern, and the `Bind` of `a`, which comes behind it.
    pub at_pats: Vec<(u32, u32)>,
    /// Those that a `let` keeps until its block ends, and its `init`.
    pub longer: Vec<(u32, (u32, u32))>,
    /// The place that the argument of a format string read last is, if it is one.
    pub shown: u32,
    /// The value of the `format_args!` read last, and which events say what it holds: from .. to.
    pub formatted: (u32, u32, u32),
    /// From which of `brief` on those of the last end of a block are, which live on. `NONE`: there was none.
    pub rest: u32,
    /// Where the initialiser of the `let` begins that is being read, or 0, and how many names there are before it.
    pub init: (u32, u32),
    /// The initialiser of the `let` whose pattern is read, if a `ref` in it is for something that is there for ever.
    keeper: Option<(u32, u32)>,
    /// Per variable of the main pass its place.
    vars: Vec<u32>,
    pub pend: Option<Pend>,
    pub sc: Sc,
    /// The patterns of arms: the event of their `match`, and from which event to which they are.
    pub heads: Vec<(u32, u32, u32)>,
    /// The event of the `match` whose guard is read next. Per guard the pointers that it has, and to which places: see
    /// `Maker::fill_holds`.
    pub guard_of: u32,
    /// How many there were in `brief` before the guard of the arm that is read, or `NONE`: what a `let` in it keeps
    /// ends with the arm.
    pub guard_from: u32,
    /// How much there was of `chained` before it.
    pub guard_chained: usize,
    pub holds: Vec<Vec<(u32, u32)>>,
    /// The part of it that the pattern at the cursor is for.
    pub pp: u32,
    /// Where the condition read last may fail, or `NONE` if it only gives a bool.
    pub fork: u32,
    /// Where it begins.
    pub from: u32,
    /// The fn that is called, if it has bounds, and where its types are: for the argument that is read next.
    pub callee: Option<(FnId, u32)>,
    /// Within a coercion.
    pub co: bool,
    /// Nothing is written: who set it says itself what happens.
    pub quiet: u32,
    /// How many closures there are so far, and in which one this is.
    pub clos: u32,
    pub own: u32,
    /// Per type what `Fx::moves_out` found.
    pub moves: crate::util::Pages<u8>,
    /// 1 for types of which it is known that they have values.
    pub none: crate::util::Pages<u8>,
    pub spare: Option<Box<graph::Work>>,
    /// The value that was read last: what it is in, and where it is written. `NONE` if that is not known.
    pub val: u32,
    pub val_tk: u32,
    /// Where the operand begins of which a method is called.
    pub recv: u32,
    /// The paths that led to constants: first token, end, and which constant.
    pub consts: Vec<(u32, u32, ConstId)>,
    /// Behind the last call of which nothing was noted, and where that is written: its result ends with its statement
    /// as any does.
    pub came: (u32, u32),
    /// Of such calls that change what they are given a pointer to: where that is made, and the call. The change begins
    /// with the call.
    pub begun: Vec<(u32, u32)>,
    pub calls: Vec<Called>,
    /// Uses of constants of impls and traits; what the last such constant was given for its parameters; where the path
    /// of the pattern at the cursor begins.
    pub named: Vec<super::constlife::Named>,
    pub of_const: Ty,
    pub path: u32,
    pub args: Vec<u32>,
    /// Which parameter is in which place.
    pub params: Vec<(u32, u32)>,
    /// The same of closures: which closure, the place, and the type that was written, or 0. `ALONE`: nothing says its
    /// type, neither the text nor what the closure is for.
    pub asked: Vec<(u32, u32, u32)>,
    /// The value that each closure is, in this order, and which closure that is.
    pub closed: Vec<(u32, u32)>,
    /// The calls that stand for a fn that became a pointer, see `REIFIED`.
    pub pointed: Vec<u32>,
    /// Blocks with items of their own that have been read, the inner ones first: from where, to where, and their
    /// module.
    pub mods: Vec<(u32, u32, u32)>,
    /// The module of the last such block around the cursor, or 0.
    pub block: u32,
    /// Types that are written in such blocks: from where, to where, and that module. What a macro makes there lies
    /// elsewhere.
    pub written: Vec<(u32, u32, u32)>,
    /// The closures of which only `FnOnce` is asked where they stand.
    pub once: Vec<u32>,
    /// The closures that are coroutines. Such a one gives to a pair: what it yields, and what it returns.
    pub flows: Vec<u32>,
    /// The closures of which `FnMut` is asked where they stand, and no more.
    pub changing: Vec<u32>,
    /// What is asked of the next closure: `FNONCE`, `FNMUT`, `FN` or `NONE`.
    pub asked_kind: Option<TraitId>,
    /// Does nothing say what the parameters of the next closure are?
    pub free: bool,
    /// The arguments read so far of the calls around the cursor, one call after the other.
    pub given: Vec<u32>,
    /// That of the last index by an own `Index`.
    pub by: Ty,
    /// The type of the index that leads to a place.
    pub indices: std::collections::HashMap<u32, Ty>,
    pub known: lifetimes::Known,
    pub solver: Box<(solve::Solver, solve::log::Log)>,
}
impl Trail {
    pub fn clear(&mut self) {
        self.l.clear();
        self.nodes.clear();
        self.wide.clear();
        self.ranges.clear();
        self.rests.clear();
        self.kept.clear();
        self.heads.clear();
        self.holds.clear();
        self.forever.clear();
        self.brief.clear();
        self.chained.clear();
        self.longer.clear();
        self.formatted = (NONE, 0, 0);
        self.rest = NONE;
        self.guard_from = NONE;
        self.within.clear();
        self.bounded.clear();
        self.at_pats.clear();
        self.init = (0, 0);
        self.vars.clear();
        self.consts.clear();
        self.came = (0, 0);
        self.begun.clear();
        self.calls.clear();
        self.named.clear();
        self.args.clear();
        self.params.clear();
        self.asked.clear();
        self.closed.clear();
        self.pointed.clear();
        self.mods.clear();
        self.block = 0;
        self.written.clear();
        self.once.clear();
        self.flows.clear();
        self.changing.clear();
        self.asked_kind = None;
        self.given.clear();
        self.indices.clear();
        self.by = Ty::NONE;
        self.pend = None;
        self.val = NONE;
        (self.quiet, self.clos, self.own) = (0, 0, 0);
    }
    #[inline]
    pub fn put(&mut self, k: K, x: u8, tk: u32, node: u32, ty: u32) {
        self.flush();
        if k == ClosureEnd {
            self.val = NONE;
        }
        if self.quiet == 0 {
            self.l.push(Ev { k, x, tk, node, ty });
        }
    }
    #[inline]
    pub fn flush(&mut self) {
        let Some(p) = self.pend.take() else { return };
        (self.val, self.val_tk) = (p.node, p.tk);
        if self.quiet == 0 {
            self.l.push(Ev { k: Use, x: 0, tk: p.tk, node: p.node, ty: p.ty.bits() });
        }
    }
    /// Where the next event will be.
    #[inline]
    pub fn at(&mut self) -> u32 {
        self.flush();
        self.l.len() as u32
    }
    /// Is the value that was read last what the last event made?
    pub fn just_made(&self) -> bool {
        self.l.last().is_some_and(|e| matches!(e.k, Lend | Call))
    }
    /// The operand is used as `k`, if it is a place.
    #[inline]
    pub fn take_as(&mut self, k: K) {
        let Some(p) = self.pend.take() else { return };
        let was = std::mem::replace(&mut self.val, NONE);
        self.put(k, 0, p.tk, p.node, p.ty.bits());
        if k == Set && was != NONE && self.carries(was) {
            self.put(Give, 0, p.tk, p.node, was);
        }
        if k == Use {
            (self.val, self.val_tk) = (p.node, p.tk);
        }
    }
    /// The operand is an argument of a call.
    pub fn arg(&mut self) {
        let n = self.here();
        self.flush();
        self.given.push(n);
        self.val = NONE;
    }
    pub fn args_of(&self, c: &Called) -> Vec<u32> {
        self.args[c.args.0 as usize..c.args.1 as usize].to_vec()
    }
    /// The place that the operand is, or that the value read last is in.
    pub fn here(&self) -> u32 {
        self.pend.map_or(self.val, |p| p.node)
    }
    /// The `&mut` that was made last does not wait for the call that it is made for.
    fn at_once(&mut self) {
        if let Some(e) = self.l.iter_mut().rev().take(3).find(|e| e.k == Mut) {
            e.x = 0;
        }
    }
    /// The value read last, which is of type `ty` and written at `tk`, is `n`.
    pub fn made(&mut self, n: u32, tk: u32) {
        (self.val, self.val_tk) = (n, tk);
    }
    /// The value read last goes to the place `to`.
    pub fn give(&mut self, to: u32) {
        self.give_as(0, to);
    }
    /// The same to who calls the body: `x` is `YIELDS` if it goes on after that.
    pub fn give_out(&mut self, x: u8) {
        self.give_as(x, NONE);
    }
    fn give_as(&mut self, x: u8, to: u32) {
        self.flush();
        let (from, tk) = (std::mem::replace(&mut self.val, NONE), self.val_tk);
        if from != NONE && from != to && self.carries(from) {
            self.put(Give, x, tk, to, from);
        }
    }
    /// The value of a branch goes to `to`, that of all branches. It is made there, and so before the values without a
    /// name in the branch end. But a pointer is lent anew behind that.
    pub fn give_branch(&mut self, to: u32, pointer: bool) {
        self.flush();
        let before = self.l.len();
        let ends = self.l.last().is_some_and(|e| e.k == Dead && e.x == 1);
        self.give(to);
        if ends && !pointer && self.l.len() == before + 1 {
            self.l.swap(before - 1, before);
        }
    }
    /// The variables among the places from `n` on do not end with their block.
    /// They end as `longer_than_block` says.
    pub fn keep(&mut self, n: u32) {
        for i in n..self.nodes.len() as u32 {
            if matches!(self.nodes[i as usize].el, El::Var(_)) {
                self.kept.push(i);
                self.longer.push((i, (0, 0)));
            }
        }
    }
    /// A pointer was made to the place `n`: if that is in a value without a name, this ends with the statement.
    pub fn passing(&mut self, n: u32) {
        if self.passes(n) {
            self.brief.push(self.nodes[n as usize].root);
        }
    }
    /// Was `n`, a value without a name that was read just now, made of parts one of which is a variable, a pointer to
    /// one or what a call gave? Then it is no constant.
    fn holds_local(&self, n: u32) -> bool {
        let named = |n: u32| matches!(self.nodes[self.nodes[n as usize].root as usize].el, El::Var(_));
        let begin = self
            .l
            .iter()
            .rposition(|e| e.k == Give && e.node != NONE && self.nodes[e.node as usize].root != n && named(e.node))
            .unwrap_or(0);
        self.l[begin..].iter().any(|e| {
            let part = e.k == Give && e.node != NONE && e.node != n && self.nodes[e.node as usize].root == n;
            part && (named(e.ty)
                || self.l[begin..].iter().any(|b| b.k == Lend && b.node == e.ty && named(b.ty))
                || self.calls.iter().rev().any(|c| c.to == self.nodes[e.ty as usize].root))
        })
    }
    /// The same for one that the `let` being read keeps: it ends with the block of that.
    pub fn lasts(&mut self, n: u32) {
        let root = self.nodes[n as usize].root;
        let way = &mut self.nodes[root as usize].way;
        // Only one that was there is looked for.
        if *way & LASTS == 0 || !self.longer.iter().any(|x| x.0 == root) {
            *way |= LASTS;
            self.longer.push((root, self.init));
        }
    }
    /// A `let`, whose initialiser was `init`, takes apart a value by a pattern that borrows it, and so keeps it.
    pub fn kept_by_let(&mut self, init: (u32, u32)) {
        let n = self.sc.node;
        let root = self.nodes[n as usize].root;
        // A part of a variable ends with that.
        if self.nodes[root as usize].el != El::Value {
            return;
        }
        if self.forever.contains(&root) {
            self.keeper = Some(init);
            return;
        }
        let around = std::mem::replace(&mut self.init, init);
        self.lasts(n);
        self.init = around;
    }
    /// An operator follows: what its left operand borrows, from number `from` on, does not live on after all.
    #[cold]
    pub fn not_longer(&mut self, from: usize) {
        for i in (from..self.longer.len()).rev() {
            // Not what a `let` in it keeps.
            if self.longer[i].1 == self.init {
                let n = self.longer.remove(i).0;
                self.passing(n);
            }
        }
    }
    /// Those that a `super let` keeps, from number `from` on: they end with the `let` around it if that keeps them
    /// (`ext`), or with the statement.
    pub fn longer_than_block(&mut self, from: usize, ext: bool) {
        for i in from..self.longer.len() {
            if ext {
                self.longer[i].1 = self.init;
            } else {
                self.brief.push(self.longer[i].0);
            }
        }
        if !ext {
            self.longer.truncate(from);
        }
    }
    /// The values without a name that a `const` block has made do not end, those behind the first of `longer` and the
    /// places from number `from` on: as if they had ended. `brief` stays, as events name places in it by their number.
    #[cold]
    pub fn lasting(&mut self, longer: usize, from: usize) {
        self.longer.truncate(longer);
        for i in from as u32..self.nodes.len() as u32 {
            if self.nodes[i as usize].root == i && self.is_temp(i) {
                self.nodes[i as usize].way |= ENDED;
                self.kept.push(i);
            }
        }
    }
    /// Is the value that was read last a fn item that has just become a pointer?
    pub fn is_reified(&self) -> bool {
        self.l
            .last()
            .is_some_and(|e| e.k == Item && e.x == REIFIED && e.node == self.val)
    }
    /// Is `n` in a value without a name of which nobody has said yet when it ends?
    pub fn passes(&self, n: u32) -> bool {
        let Some(root) = self.nodes.get(n as usize).map(|x| x.root) else {
            return false;
        };
        self.is_temp(root) && self.quiet == 0 && !self.brief.contains(&root) && !self.kept.contains(&root)
    }
    /// The statement at `tk` ends, before which there were `from` of them.
    #[inline]
    pub fn passed(&mut self, from: &mut u32, tk: u32) {
        if self.brief.len() as u32 > *from {
            self.over(*from, self.brief.len() as u32, tk, true);
        }
        *from = self.brief.len() as u32;
    }
    /// The pattern of an arm of the `match` that is event `of` was read, since event `from`.
    pub fn head(&mut self, of: u32, from: u32) {
        let to = self.at();
        if self.quiet == 0 {
            self.heads.push((of, from, to));
        }
    }
    /// Those from number `from` to `to` end at `tk`, but for what has ended. `all`: on all ways.
    fn over(&mut self, mut from: u32, mut to: u32, tk: u32, all: bool) {
        let gone = |me: &Self, n: u32| me.nodes[n as usize].way & ENDED != 0;
        if (from..to).any(|i| gone(self, self.brief[i as usize])) {
            let l: Vec<u32> = self.brief[from as usize..to as usize]
                .iter()
                .copied()
                .filter(|n| !gone(self, *n))
                .collect();
            from = self.brief.len() as u32;
            self.brief.extend(l);
            to = self.brief.len() as u32;
        }
        if all {
            for i in from..to {
                self.nodes[self.brief[i as usize] as usize].way |= ENDED;
            }
        }
        if to > from {
            self.put(Dead, 1, tk, from, to);
        }
    }
    /// Can a lifetime be in it? Not in a number.
    fn carries(&self, n: u32) -> bool {
        !self.nodes[n as usize].ty.is_prim()
    }
    /// Types are written from `q` to `end`.
    pub fn writes(&mut self, q: u32, end: u32) {
        if self.block != 0 {
            self.written.push((q, end, self.block));
        }
    }
    /// The type at `q` was written for the place `n`. 0: none was, or it names no lifetimes.
    pub fn told(&mut self, n: u32, q: u32) {
        if q != 0 {
            self.writes(q, q + 1);
            self.put(Told, 0, q, n, q);
        }
    }
    /// The same of a value that a pattern takes apart: it may live longer.
    pub fn told_scrut(&mut self, q: u32) {
        if q != 0 {
            self.writes(q, q + 1);
            self.put(Told, 1, q, self.sc.node, q);
        }
    }
    /// A pointer of type `ty` to the place `n` is made at `tk`.
    pub fn point(&mut self, n: u32, tk: u32, ty: Ty) {
        if n == NONE {
            return self.val = NONE;
        }
        let to = self.root(El::Temp, ty);
        let r = self.nodes[n as usize].root;
        self.nodes[r as usize].lent = true;
        self.put(Lend, 0, tk, to, n);
        self.made(to, tk);
    }
    /// The same for the operand of the `&` at `amp`.
    pub fn lent(&mut self, k: K, amp: u32) {
        if let Some(p) = &mut self.pend {
            p.tk = amp;
        }
        self.take_as(k);
    }
    /// The parameters of closure `own` in `asked`, which is in the order of the closures.
    pub fn asked_of(&self, own: u32) -> &[(u32, u32, u32)] {
        let l = &self.asked[self.asked.partition_point(|x| x.0 < own)..];
        &l[..l.partition_point(|x| x.0 == own)]
    }
    /// The events from `n` on have not happened.
    pub fn cut(&mut self, n: u32) {
        self.l.truncate(n as usize);
        for l in [&mut self.within, &mut self.bounded] {
            l.truncate(l.partition_point(|x| x.2 <= n));
        }
        self.at_pats.truncate(self.at_pats.partition_point(|x| x.1 < n));
        self.pend = None;
    }

    // ------------------------------------------------------------ places
    pub fn root(&mut self, el: El, ty: Ty) -> u32 {
        let i = self.nodes.len() as u32;
        self.nodes.push(Place {
            par: NONE,
            el,
            ty,
            root: i,
            child: NONE,
            next: NONE,
            own: self.own,
            over: false,
            lent: false,
            way: 0,
        });
        i
    }
    /// The place `el` of type `ty` in `par`.
    pub fn step(&mut self, par: u32, el: El, ty: Ty) -> u32 {
        let up = &self.nodes[par as usize];
        let (root, first, over) = (up.root, up.child, up.over | (el == El::Over));
        let (mut i, mut n) = (first, 0);
        while i != NONE {
            if n == FEW {
                match self.step_wide(par, el, ty) {
                    Some(i) => return i,
                    None => break,
                }
            }
            n += 1;
            let x = &self.nodes[i as usize];
            // `Deref` leads to different types when a method goes on by it more than once.
            if x.el == el && (el != El::Over || x.ty == ty) {
                // Where a value was made of its parts, their types were not said.
                if x.ty == Ty::NONE {
                    self.nodes[i as usize].ty = ty;
                }
                return i;
            }
            i = x.next;
        }
        let i = self.nodes.len() as u32;
        self.nodes
            .push(Place { par, el, ty, root, child: NONE, next: first, own: 0, over, lent: false, way: 0 });
        self.nodes[par as usize].child = i;
        if n == FEW {
            if let Some(m) = self.wide.get_mut(&par) {
                m.entry(el).or_default().push(i);
            }
        }
        i
    }
    /// The same if `par` has many: they are in a table.
    #[cold]
    fn step_wide(&mut self, par: u32, el: El, ty: Ty) -> Option<u32> {
        let nodes = &self.nodes;
        let l = self.wide.entry(par).or_insert_with(|| {
            let mut m: std::collections::HashMap<El, Vec<u32>> = Default::default();
            let mut i = nodes[par as usize].child;
            while i != NONE {
                m.entry(nodes[i as usize].el).or_default().push(i);
                i = nodes[i as usize].next;
            }
            m
        });
        l.get(&el)?
            .iter()
            .copied()
            .find(|i| el != El::Over || nodes[*i as usize].ty == ty)
    }
    /// The operand is now this place in the one it was.
    pub fn go(&mut self, el: El, ty: Ty) {
        let Some(p) = self.pend else { return };
        let node = self.step(p.node, el, ty);
        self.pend = Some(Pend { tk: p.tk, node, ty });
    }
    /// The operand at `tk` is a value of type `ty` in no place.
    pub fn temp(&mut self, tk: u32, ty: Ty) {
        let node = self.root(El::Temp, ty);
        self.give(node);
        self.pend = Some(Pend { tk, node, ty });
    }
    /// The value of `p`, a new one, was given to it last: it was not.
    pub fn unsaid(&mut self, p: Option<Pend>) {
        let root = p.and_then(|p| self.nodes.get(p.node as usize)).map(|x| x.root);
        if self.l.last().is_some_and(|e| e.k == Give && Some(e.node) == root) {
            self.l.pop();
        }
    }
    /// The steps from the root of `n` to it, and the types there.
    fn chain(&self, mut n: u32) -> Vec<(El, Ty)> {
        let mut l = vec![];
        while n != NONE {
            let x = &self.nodes[n as usize];
            l.push((x.el, x.ty));
            n = x.par;
        }
        l.reverse();
        l
    }
    pub fn is_temp(&self, n: u32) -> bool {
        self.nodes[self.nodes[n as usize].root as usize].el == El::Temp
    }
    /// The pattern at the cursor is for a part of what the last one was for.
    pub fn part(&mut self, el: El) {
        self.pp = self.step(self.pp, el, Ty::NONE);
    }
    fn var(&mut self, i: u32, tk: u32, ty: Ty) -> u32 {
        let n = self.root(El::Var(tk), ty);
        if self.vars.len() <= i as usize {
            self.vars.resize(i as usize + 1, NONE);
        }
        self.vars[i as usize] = n;
        n
    }

    // ------------------------------------------------------------ ways
    /// The branch after a condition. A `let` in it has made one already, before its pattern.
    pub fn forks(&mut self, k: K, tk: u32) {
        let own = std::mem::replace(&mut self.fork, NONE) != NONE;
        self.put(k, own as u8, tk, 0, self.from);
    }
    /// If what was read last is made of `&&` and `||`, it is negated.
    pub fn not(&mut self, tk: u32) {
        if self.pend.is_none() && self.l.last().is_some_and(|e| matches!(e.k, LogicEnd | Not)) {
            self.put(Not, 0, tk, 0, 0);
        }
    }
    pub fn fails(&mut self, tk: u32) {
        self.fork = self.at();
        self.put(Fails, 0, tk, 0, 0);
    }
}

impl Fx<'_> {
    /// Is the body of `f` one to be checked?
    pub(super) fn to_check(&self, f: FnId) -> bool {
        let g = self.g;
        let fun = &g.fns[f];
        g.bck != 0
            && f >= g.base.fns
            && !fun.derived()
            && fun.has_body()
            && !self.thunk
            && !self.wide
            && !self.cread
            && !g.in_lib(fun.module)
    }
    /// The variable `i` is written at `tk`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_var(&mut self, tk: u32, i: u32) {
        self.tl.flush();
        let ty = self.vars[i as usize].ty();
        let node = self.tl.vars.get(i as usize).copied().unwrap_or(NONE);
        let node = if node == NONE {
            let n = self.tl.root(El::Temp, ty);
            self.tl.kept.push(n);
            n
        } else {
            node
        };
        self.tl.pend = Some(Pend { tk, node, ty });
    }
    /// The pointer of type `ty` is followed.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_deref(&mut self, ty: Ty) {
        if self.tl.pend.is_none() {
            if !self.tl.co {
                return;
            }
            self.tl.temp(self.p, ty);
        }
        let (_, to) = self.deref_ty(ty);
        // A method that is looked for once more does not go further.
        if let Some(p) = self.tl.pend {
            let t = self.sh(p.ty);
            if mods(t) == 0 || t != self.sh(ty) && t == self.sh(to) {
                return;
            }
        }
        self.tl.go(El::Deref, to);
    }
    /// An own `Deref` or `Index` is called for the operand. If that is in a value without a name that has a destructor,
    /// as `*a.borrow()`, this runs at the end of the statement, or when the variables of the `let` end that keeps it,
    /// also where nobody lends what is behind it. `ext`: a `let` keeps it.
    pub(super) fn tl_guard_ends(&mut self, ext: bool) {
        let Some(root) = self.tl.pend.map(|p| self.tl.nodes[p.node as usize].root) else {
            return;
        };
        if self.tl.passes(root) && self.nd(self.sh(self.tl.nodes[root as usize].ty)) {
            if ext {
                self.tl.lasts(root);
            } else {
                self.tl.passing(root);
            }
        }
    }
    /// The type of the field `f` of a value of type `ty`.
    #[cold]
    pub(super) fn tl_type(&mut self, ty: Ty, f: u32) -> Ty {
        let (ty, t) = (self.sh(ty), self.g.fields[f as usize].ty);
        if !ty.is_local() {
            if !matches!(self.g.itself(ty), Some(Tk::App(..))) {
                return self.plain_ty(t);
            }
            if self.g.canon(ty) && !self.g.plain(ty) {
                return self.nz(t);
            }
        }
        let gv = self.app_args(ty);
        self.inst(t, gv)
    }
    /// The field `f` of a value of type `was`, `f` as in `El::Field`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_field(&mut self, was: Ty, f: u32, ty: Ty) {
        if self.tl.pend.is_none() {
            if mods(self.sh(was)) == 0 {
                // A part of a value.
                if self.tl.val != NONE {
                    self.tl.val = self.tl.step(self.tl.val, El::Field(f), ty);
                }
                return;
            }
            self.tl.temp(self.p, was);
            self.tl_deref(was);
        }
        self.tl.go(El::Field(f), ty);
    }
    /// The static `c` is named at `tk`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_static(&mut self, c: ConstId, tk: u32, ty: Ty) {
        let c = &self.g.consts[c];
        if !c.kind.is_static() {
            return;
        }
        let node = self.tl.root(
            if c.kind == ConstKind::Static {
                El::Frozen(c.name)
            } else {
                El::Static
            },
            ty,
        );
        self.tl.pend = Some(Pend { tk, node, ty });
    }
    /// What is behind the brackets of `e[..]` at `lb`, where the operand `e` was `p`, of type `was`. The events since
    /// are from `n` on.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_index(
        &mut self,
        (p, val): (Option<Pend>, (u32, u32)),
        ext: bool,
        was: Ty,
        ty: Ty,
        n: usize,
        lb: u32,
    ) {
        // Behind a `Deref` of the operand, which has no place, it was said already.
        let inside = lb + 1..=lb + self.g.tok(lb).payload();
        if p.is_none() && self.tl.pend.is_some_and(|x| self.tl.is_temp(x.node) && !inside.contains(&x.tk)) {
            return;
        }
        // What was read on the way to the brackets is said by the place itself.
        let mut way = vec![];
        if let Some(x) = self.tl.pend.filter(|x| p.is_some() && self.tl.is_temp(x.node)) {
            if !inside.contains(&x.tk) {
                way = self.tl.chain(x.node);
            }
            self.tl.pend = None;
        }
        self.tl.flush();
        for i in n..self.tl.l.len() {
            let e = self.tl.l[i];
            if e.tk == lb && e.k == Use && self.tl.is_temp(e.node) && self.tl.nodes[e.node as usize].over {
                if p.is_some() {
                    way = self.tl.chain(e.node);
                }
                self.tl.l[i].k = Nothing;
            }
        }
        self.tl.pend = p;
        if p.is_none() {
            (self.tl.val, self.tl.val_tk) = val;
            self.tl.temp(self.p, was);
        }
        let mut t = self.sh(was);
        loop {
            // The own `Deref`s that were followed to what has an `Index`.
            if way.first().is_some_and(|x| self.sh(x.1) == t) {
                for (el, to) in std::mem::take(&mut way)
                    .drain(1..)
                    .take_while(|x| matches!(x.0, El::Deref | El::Over))
                {
                    self.tl.go(el, to);
                    t = self.sh(to);
                }
                continue;
            }
            if mods(t) == 0 && self.adt_of(t).is_none_or(|a| !self.g.is_lang(a, La::BOX)) {
                break;
            }
            if mods(t) != 0 {
                self.tl_deref(t);
                t = self.deref_ty(t).1;
            } else {
                let Lt::App(_, s) = self.lk(t) else { break };
                t = self.telem(s, 0);
                self.tl.go(El::Deref, t);
            }
            t = self.sh(t);
        }
        // An index that is a range leads to a slice, by a call.
        let one = match self.lk(t) {
            Lt::Array(e, _) | Lt::Slice(e) => {
                let (e, ty) = (self.sh(e), self.sh(ty));
                e == ty || self.same(e, ty) != Answer::No
            }
            _ => false,
        };
        if !one {
            self.tl_guard_ends(ext);
        }
        self.tl.go(if one { El::Index } else { El::Over }, ty);
        if let (true, Some(p)) = (one, self.tl.pend) {
            if self.tl.l[n..].iter().any(|e| matches!(e.k, K::Mut | K::Set | K::Change)) {
                let to = self.tl.l.len() as u32;
                self.tl.bounded.push((p.node, n as u32, to));
            }
        }
        if let (false, Some(p)) = (one, self.tl.pend) {
            let by = std::mem::replace(&mut self.tl.by, Ty::NONE);
            if by != Ty::NONE {
                self.tl.indices.insert(p.node, by);
            }
            if self.tl.l.len() > n {
                let to = self.tl.l.len() as u32;
                self.tl.within.push((p.node, n as u32, to));
            }
        }
    }
    /// Is the operand `e` a value? Then the place noted last was a part of it.
    #[cold]
    pub(super) fn tl_val(&mut self, e: E) {
        if matches!(e.v(), S(_) | M(..) | J(..) | Done) {
            self.tl.flush();
        }
    }
    /// There is a value of type `ty`, which may be one that has none.
    /// The token that was read last, where something ends.
    #[inline]
    pub(super) fn last_token(&self) -> u32 {
        // At the end of a fn the cursor goes back to its last expression. If a macro made that, there is no token
        // before it.
        if self.p >= crate::X0 && self.p == self.tail {
            self.p
        } else {
            self.p.max(1) - 1
        }
    }
    #[inline]
    pub(super) fn tl_ends(&mut self, ty: Ty) {
        self.tl.flush();
        if ty != t::NEVER && (ty.is_prim() || mods(ty) != 0) {
            return;
        }
        // Most types have values, which mostly is known already. It cannot be asked here: a closure in the type may not
        // be read yet.
        if self.tl.none.get(ty.bits() as usize) == 1
            || !ty.is_row()
                && matches!(
                    self.lk_any(self.sh(ty)),
                    Lt::IntVar | Lt::FloatVar | Lt::Ptr(_) | Lt::FnPtr(_, _) | Lt::FnDef(..)
                )
        {
            return;
        }
        // But no closure is in a struct or an enum without parameters.
        if ty.is_row() && matches!(self.g.itself(ty), Some(Tk::Struct(_) | Tk::Enum(_))) && !self.valueless(ty) {
            return;
        }
        let at = self.last_token();
        self.tl.put(Ends, 0, at, 0, ty.bits());
    }
    /// The operand becomes a value of type `w`: a `&mut` is lent on, in a closure a `&` as well.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_coerce(&mut self, w: Ty) {
        if w == Ty::NONE || mods(w) == 0 {
            return;
        }
        let k = self.der(w).0;
        let Some(p) = self.tl.pend else {
            return if k > MUTREF { self.tl_raw(w) } else { self.tl_behind(w) };
        };
        let t = self.sh(p.ty);
        // In a closure a `&` is lent on too: what is captured is then what it points to, not the variable.
        let on = mods(t) != 0
            && match self.der(t).0 {
                MUTREF => true,
                REF => self.tl.own != 0,
                _ => false,
            };
        if !on {
            return if k > MUTREF {
                self.tl.flush();
                self.tl_raw(w)
            };
        }
        let m = matches!(k, MUTREF | MPTR);
        self.tl_deref(t);
        // `&mut &mut T` to `&mut T` is one step.
        let to = self.der(w).1;
        let (mut x, to) = (self.deref_ty(t).1, self.sh(to));
        x = self.sh(x);
        while x != to && mods(x) != 0 && mods(to) == 0 && self.derefs_to(x, to).is_some() {
            self.tl_deref(x);
            x = self.deref_ty(x).1;
            x = self.sh(x);
        }
        self.tl_relent(m, if k > MUTREF { w } else { Ty::NONE });
        if m && self.changes_kind(x, to) {
            self.tl.at_once();
        }
    }
    /// Does a pointer to an `x` become one to a `to` by a call of `deref_mut` or by losing a size? That changes what it
    /// points to at once: `take(v, v.len())` is an error where a `&mut Vec` becomes a `&mut [T]`.
    fn changes_kind(&mut self, x: Ty, to: Ty) -> bool {
        if x == to || mods(to) != 0 || self.is_var(x) || self.is_var(to) {
            return false;
        }
        let own = self.adt_of(x);
        // What is in a box is behind it without a call.
        if own == Some(self.g.lang_adt(La::BOX)) && self.adt_of(to) != own {
            let inner = self.app_args(x);
            return self.changes_kind(self.sh(self.ltl[inner as usize]), to);
        }
        self.unsized_(to) && !self.unsized_(x) || (own.is_some() || self.is_param(x)) && self.adt_of(to) != own
    }
    /// An expression ends at the cursor that lets go of its values before the statement does: a condition, an arm, an
    /// operand of `&&`. There were `from` values in `Trail::brief` before it. `all`: on all ways.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_past(&mut self, from: u32, all: bool) {
        if self.tl.brief.len() as u32 <= from {
            return;
        }
        self.tl.flush();
        let at = self.last_token();
        self.tl.over(from, self.tl.brief.len() as u32, at, all);
    }
    /// The body behind a condition ends, and with it all since that began, the last first: what each `let` bound, then
    /// the temporaries that this may borrow from. `chained`, `mark` and `from` are what there was of `Trail::chained`,
    /// `undo` and `Trail::brief` before the condition.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_condition_ends(&mut self, chained: usize, mark: usize, from: u32, all: bool) {
        let mut to = self.tl.brief.len() as u32;
        let further = self.tl.chained.split_off(chained);
        for (mark, from) in std::iter::once((mark, from)).chain(further).rev() {
            self.pop_scope(mark);
            if to > from {
                self.tl.flush();
                let at = self.last_token();
                self.tl.over(from, to, at, all);
                to = from;
            }
        }
    }
    /// The value read last, a pointer to a pointer, becomes one of type `w` to what is behind that.
    fn tl_behind(&mut self, w: Ty) {
        let Some(v) = self.tl.nodes.get(self.tl.val as usize).map(|n| self.sh(n.ty)) else {
            return;
        };
        if v == Ty::NONE || mods(v) == 0 || self.der(v).0 > MUTREF {
            return;
        }
        let (m, to) = (self.der(w).0 == MUTREF, self.der(w).1);
        let (from, to) = (self.der(v).1, self.sh(to));
        let from = self.sh(from);
        if from == to || mods(from) == 0 || self.derefs_to(from, to).is_none() {
            return;
        }
        self.tl_way(v, to);
        self.tl_relent(m, Ty::NONE);
    }
    /// The value read last gets a place, one of type `t`: it is that or a pointer to that.
    #[cold]
    pub(super) fn tl_held(&mut self, t: Ty) {
        let v = self.tl.nodes.get(self.tl.val as usize).map_or(Ty::NONE, |n| self.sh(n.ty));
        if v == Ty::NONE || v == t || mods(v) == 0 || self.derefs_to(v, t).is_none() {
            return self.tl.temp(self.p, t);
        }
        self.tl_way(v, t);
    }
    /// The value read last becomes a raw pointer, of type `w`: what it points to may end now, but lifetimes in that are
    /// the same.
    fn tl_raw(&mut self, w: Ty) {
        let Some(ty) = self.tl.nodes.get(self.tl.val as usize).map(|n| self.sh(n.ty)) else {
            return;
        };
        if ty == Ty::NONE || mods(ty) == 0 || self.der(ty).0 > MUTREF {
            return;
        }
        let from = std::mem::replace(&mut self.tl.val, NONE);
        let (to, w) = (self.sh(self.der(ty).1), self.sh(w));
        // `w` may be a `*const T` of a call that does not know its `T` yet.
        if to.is_local() || self.g.life_slots(to) == 0 {
            return;
        }
        let (n, tk) = (self.tl.root(El::Temp, w), self.tl.val_tk);
        self.tl.put(Give, 1, tk, n, from);
        self.tl.made(n, tk);
    }
    /// `&raw const place` and `&raw mut place`, which are of type `w`: the pointer keeps the lifetimes in the place.
    pub(super) fn tl_raw_lent(&mut self, place: u32, amp: u32, w: Ty) {
        let ty = self.sh(self.der(w).1);
        self.tl.val = NONE;
        if ty.is_prim() || ty == Ty::NONE || ty.is_local() || self.g.life_slots(ty) == 0 {
            return;
        }
        let r = self.ptr_to(ty, if self.der(w).0 == MPTR { MUTREF } else { REF });
        self.tl.point(place, amp, r);
        self.tl_raw(w);
    }
    /// Nobody uses the value read last. If it is a struct, the bounds of that must hold all the same.
    pub(super) fn tl_unused(&mut self) {
        let v = std::mem::replace(&mut self.tl.val, NONE);
        if v == NONE || !self.tl.is_temp(v) {
            return;
        }
        let t = self.sh(self.tl.nodes[v as usize].ty);
        if t == Ty::NONE || mods(t) != 0 {
            return;
        }
        // Not all of the type may be known yet: then there may be some.
        let slots = if t.is_local() { 1 } else { self.g.life_slots(t) };
        // Its destructor may use what it borrows: `{ let a = 1; Guard(&a) };`.
        if slots != 0 && self.nd(t) && self.tl.nodes[v as usize].root == v {
            self.tl.passing(v);
        }
        if t.is_local() || slots < 2 || self.g.adt(t).is_none_or(|a| a.lt == 0) {
            return;
        }
        let n = self.tl.root(El::Temp, t);
        self.tl.put(Give, 0, self.tl.val_tk, n, v);
    }
    /// The value read last, of type `ty`, is a value of its own from here on, if it was that of a place.
    pub(super) fn tl_value(&mut self, ty: Ty) {
        self.tl.flush();
        if self.tl.val == NONE || self.tl.is_temp(self.tl.val) && self.tl.nodes[self.tl.val as usize].par == NONE {
            return;
        }
        let n = self.tl.root(El::Temp, ty);
        let tk = self.tl.val_tk;
        self.tl.give(n);
        self.tl.made(n, tk);
    }
    /// An operator made a value of type `ty`. A number or a `bool` has nothing to do with the operands, which are read
    /// here if they were not yet.
    pub(super) fn tl_made(&mut self, ty: Ty) {
        self.tl.flush();
        let ty = if ty.is_local() { self.sh(ty) } else { ty };
        if ty.is_prim() || ty.is_local() && matches!(self.lk_any(ty), Lt::IntVar | Lt::FloatVar) {
            self.tl.val = NONE;
        }
    }
    /// A pointer to the operand is made without a `&` that says so. `raw`: the type of one without a lifetime, else
    /// `NONE`.
    pub(super) fn tl_relent(&mut self, m: bool, raw: Ty) {
        let Some(p) = self.tl.pend else { return };
        self.tl.take_as(if m { Mut } else { Ref });
        // A call of `deref_mut` or `index_mut` comes first: that change begins at once.
        if m && !self.tl.nodes[p.node as usize].over {
            if let Some(e) = self.tl.l.last_mut().filter(|e| e.k == Mut) {
                e.x = 1;
            }
        }
        // What is dropped with the statement holds its borrows until then.
        if raw == Ty::NONE
            && self.tl.passes(p.node)
            && self.nd(self.tl.nodes[self.tl.nodes[p.node as usize].root as usize].ty)
        {
            self.tl.passing(p.node);
        }
        let t = self.sh(p.ty);
        if raw != Ty::NONE && (t == Ty::NONE || t.is_local() || self.g.life_slots(t) == 0) {
            self.tl.val = NONE;
            return;
        }
        let ty = self.ptr_to(t, if m { MUTREF } else { REF });
        self.tl.point(p.node, p.tk, ty);
        if raw != Ty::NONE {
            self.tl_raw(raw);
        }
    }
    /// The place that is changed now lies behind a pointer, and that in what a value of type `of` led to by `Deref` or
    /// `Index`. That was lent to the other fn of these, though the change is elsewhere.
    #[cold]
    pub(super) fn tl_changed_behind(&mut self, of: Ty) {
        // It was noted already, or is still to be.
        let noted = || {
            // Behind it is what was given or lent.
            let at = self.tl.l.iter().rposition(|e| !matches!(e.k, Give | Lend))?;
            let e = self.tl.l[at];
            matches!(e.k, Set | Change | Mut).then_some((e.tk, e.node, at))
        };
        let Some((mut tk, node, at)) = self.tl.pend.map(|p| (p.tk, p.node, self.tl.l.len())).or_else(noted) else {
            return;
        };
        if self.tl.quiet != 0 {
            return;
        }
        // `&mut *s.f`, `&raw mut *s.f`: told of at the `s`.
        if self.g.tok(tk) == k::AND {
            tk += (1..3).find(|i| self.g.tok(tk + i) == kw(s::MUT)).map_or(0, |i| i + 1);
        }
        while self.g.tok(tk) == k::STAR {
            tk += 1;
        }
        let of = self.sh(of);
        let (mut n, mut behind) = (node, false);
        while self.tl.nodes[n as usize].par != NONE {
            let Place { par, el, ty, .. } = self.tl.nodes[n as usize];
            let up = self.sh(self.tl.nodes[par as usize].ty);
            if behind && matches!(el, El::Over | El::Index) && up == of {
                self.tl.l.insert(at, Ev { k: Mut, x: 0, tk, node: n, ty: ty.bits() });
                return;
            }
            behind |= el == El::Deref;
            n = par;
        }
    }
    /// The method may have been looked for behind what it was found for: the place is that of type `to`, on the way
    /// from one of type `from`.
    fn tl_step_back(&mut self, from: Ty, to: Ty) {
        let Some(p) = self.tl.pend else { return };
        if self.tl.nodes[p.node as usize].over {
            return;
        }
        let (from, to, last) = (self.sh(from), self.sh(to), self.sh(p.ty));
        if last == to {
            return;
        }
        let (Some(a), Some(b)) = (self.derefs_to(from, last), self.derefs_to(from, to)) else {
            return;
        };
        if a <= b {
            return;
        }
        let mut node = p.node;
        for _ in b..a {
            node = self.tl.nodes[node as usize].par;
            if node == NONE {
                return;
            }
        }
        self.tl.pend = Some(Pend { tk: p.tk, node, ty: to });
    }
    /// How many pointers are followed from type `t` to `to`?
    fn derefs_to(&mut self, mut t: Ty, to: Ty) -> Option<u32> {
        let mut n = 0;
        while t != to {
            if mods(t) == 0 {
                return None;
            }
            t = self.deref_ty(t).1;
            t = self.sh(t);
            n += 1;
        }
        Some(n)
    }
    /// The receiver of a call: how it is taken, what it was, and what the method wants.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_recv(&mut self, by: u32, was: E, e: E) {
        if self
            .tl
            .pend
            .is_some_and(|p| !self.tl.nodes[p.node as usize].over && !self.tl.is_temp(p.node))
        {
            self.tl_val(was);
        }
        self.tl_step_back(was.ty(), e.ty());
        // The method was found behind a pointer that has no place.
        if self.tl.pend.is_none() && by != REF {
            self.tl_way(was.ty(), e.ty());
        }
        // The value of a call of which nothing was noted, as no lifetime is in it: its end matters now.
        // The place that a number was read from has nothing to do with it.
        if self.tl.pend.is_none()
            && matches!(by, REF | MUTREF)
            && (self.tl.val == NONE || !self.nd(was.ty()) && !self.tl.calls.last().is_some_and(|c| c.to == self.tl.val))
        {
            let recv = self.tl.recv;
            let brief = recv != NONE && self.ends_soon(recv, was.ty(), by == MUTREF);
            // In `(&f()).g()` the call gave what the pointer read last leads to, not the receiver.
            let came = self.tl_came() && (self.tl.val == NONE || mods(self.sh(was.ty())) == 0);
            if brief || came || self.nd(was.ty()) && !self.lasts(by, was.ty()) {
                let tk = if came && !(recv < self.tl.came.1 && self.g.tok(recv).kind() == k::LP) {
                    self.tl.came.1
                } else if recv != NONE {
                    recv
                } else {
                    self.p
                };
                let n = self.tl.root(El::Temp, was.ty());
                self.tl.made(n, tk);
                if brief {
                    self.tl.passing(n);
                }
            }
        }
        if self.tl.pend.is_none() && matches!(by, REF | MUTREF) && self.tl.val != NONE {
            return self.tl_value_lent(by, was.ty(), e.ty());
        }
        let Some(p) = self.tl.pend else { return };
        if by != 0 {
            let ends = matches!(by, REF | MUTREF) && self.tl_part_ends(p.node, by == MUTREF);
            let raw = if by > MUTREF { self.ptr_to(e.ty(), by) } else { Ty::NONE };
            self.tl_relent(by == MUTREF, raw);
            if ends {
                self.tl.passing(p.node);
            }
            let (from, to) = (self.sh(p.ty), self.sh(e.ty()));
            if by == MUTREF && self.changes_kind(from, to) {
                self.tl.at_once();
            }
            return;
        }
        // A pointer as it is: lent on, where it is a `&mut`. The method may have been looked for behind it.
        let w = self.sh(e.ty());
        if mods(w) == 0 || self.der(w).0 > MUTREF {
            return;
        }
        let m = self.der(w).0 == MUTREF;
        let t = self.sh(p.ty);
        // Behind a `&` that matters only to a closure, which captures no more than what the pointer leads to.
        if mods(t) != 0
            && (self.der(t).0 == MUTREF || self.der(t).0 == REF && self.tl.own != 0)
            && self.deref_ty(t).1 == self.deref_ty(w).1
        {
            self.tl_deref(t);
        } else if mods(t) != 0 {
            return;
        }
        self.tl_relent(m, Ty::NONE);
    }
    /// Is the place `n`, of which a method is called, a part of a value without a name that ends with the statement, as
    /// in `[x][0].f()`? That value is written where the receiver begins.
    fn tl_part_ends(&mut self, n: u32, m: bool) -> bool {
        let recv = self.tl.recv;
        if recv == NONE || !self.tl.passes(n) {
            return false;
        }
        let way = self.tl.chain(n);
        if mods(self.sh(way[0].1)) != 0 {
            return false;
        }
        // It is told of what an own `Deref` is called on.
        let mut of = recv;
        while matches!(self.g.tok(of).kind(), k::LP | k::NTO | k::STAR) {
            of += 1;
        }
        let by_deref = self.g.tok(of - 1) == k::STAR && of > recv;
        if let Some(p) = &mut self.tl.pend {
            p.tk = if by_deref { of } else { recv };
        }
        let direct = way.iter().all(|x| x.0 != El::Deref);
        direct && way.len() > 1 && !self.cmode && self.lasts_or_not(recv, m) == Some(false)
    }
    /// The outer `&` of the `&&` at `amp`, of type `ty`: it borrows the pointer that was read last, which has no name.
    #[cold]
    pub(super) fn tl_twice(&mut self, amp: u32, ty: Ty, ext: bool) {
        let n = self.tl.here();
        self.tl.point(n, amp, ty);
        if self.tl.passes(n) && !self.lasting(amp + 1, false) {
            if ext {
                self.tl.lasts(n)
            } else {
                self.tl.passing(n)
            }
        }
    }
    /// Is the receiver a constant that is there for ever? Its type may need drop where this value does not, as `None`
    /// of an `Option<String>`.
    #[cold]
    fn lasts(&mut self, by: u32, ty: Ty) -> bool {
        by == REF && self.tl.recv != NONE && self.lasting_recv(self.tl.recv, ty)
    }
    /// Is what the method whose name was read last is called of the result of a call of which nothing was noted?
    fn tl_came(&self) -> bool {
        let q = self.tl.came.0;
        q != 0 && q + 2 <= self.p && (q..self.p - 2).all(|q| self.g.tok(q) == k::RP)
    }
    /// The method takes a pointer to a value without a name, of type `was`, or to what that leads to, of type `to`.
    fn tl_value_lent(&mut self, by: u32, was: Ty, to: Ty) {
        let n = self.tl.val;
        // Constants and what is made of them are there for ever.
        let made = by == MUTREF
            || self.nd(was) && !self.lasts(by, was)
            || self.tl_came()
            || self.tl.calls.last().is_some_and(|c| {
                c.to == n
                    && c.f
                        .is_none_or(|f| !self.g.fns[f].derived() && !(c.args.0 == c.args.1 && self.promotable_fn(f)))
            });
        self.tl_way(was, to);
        // `[a, b].iter()` borrows the array, though the method is one of slices.
        let mut array = false;
        if self.tl.pend.is_some() {
            self.tl_relent(by == MUTREF, Ty::NONE);
        } else {
            let (is, t) = (self.sh(self.tl.nodes[n as usize].ty), self.sh(to));
            array = is != t && matches!(self.lk_any(is), Lt::Array(..)) && matches!(self.lk_any(t), Lt::Slice(_));
            if is != t && !array {
                return;
            }
            let ty = self.ptr_to(is, by);
            self.tl.point(n, self.tl.val_tk, ty);
        }
        // Nothing is in a `[]`, which is there for ever.
        let empty = matches!(self.lk_any(self.tl.nodes[n as usize].ty), Lt::Array(_, Len::ZERO));
        if !empty && (made || array && !self.lasts(by, was) || self.tl.holds_local(n)) {
            if let Some(e) = self.tl.l.last().filter(|e| e.k == Lend) {
                let of = e.ty;
                self.tl.passing(of);
            }
        }
    }
    /// The operand, a value of type `was`, was followed to one of type `to`, for which a method is looked for once
    /// more.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_way(&mut self, was: Ty, to: Ty) {
        let (from, to) = (self.sh(was), self.sh(to));
        if self.tl.pend.is_some() || from == to || self.derefs_to(from, to).is_none() {
            return;
        }
        self.tl.temp(self.p, from);
        let mut t = from;
        while t != to {
            self.tl_deref(t);
            t = self.deref_ty(t).1;
            t = self.sh(t);
        }
    }
    /// A value of type `ty` that is written at `tk` is made of parts: what they go to.
    pub(super) fn tl_whole(&mut self, tk: u32, ty: Ty) -> u32 {
        if self.tl_on {
            self.tl.flush();
            self.tl.val = NONE;
            let _ = tk;
            self.tl.root(El::Temp, ty)
        } else {
            NONE
        }
    }
    /// The value read last is the part `el` of it.
    #[inline]
    pub(super) fn tl_part(&mut self, whole: u32, el: El) {
        if self.tl_on && whole != NONE {
            let n = self.tl.step(whole, el, Ty::NONE);
            self.tl.give(n);
        }
    }
    /// Can what is at `n` hold a lifetime? A number does not.
    pub(super) fn tl_holds(&mut self, n: u32) -> bool {
        if n == NONE || !self.tl.carries(n) {
            return false;
        }
        let t = self.sh(self.tl.nodes[n as usize].ty);
        !t.is_prim() && (!t.is_local() || !matches!(self.lk_any(t), Lt::IntVar | Lt::FloatVar))
    }
    /// An operator follows, and this is its left operand. `compares`: that is only looked at, as by `eq(&l, &r)`.
    pub(super) fn tl_left(&mut self, compares: bool) -> Left {
        let n = self.tl.here();
        let holds = self.tl_holds(n);
        let place = self.tl.pend;
        let mut left = Left { node: if holds { n } else { NONE }, place: place.is_some(), at: 0 };
        if compares {
            self.tl.take_as(Look);
            // The right side may change it only if there is more than a name or a literal.
            let q = self.p + (self.t() == k::AND) as u32;
            let simple = matches!(self.g.tok(q).kind(), k::STR | k::INT | k::IDENT | k::CHAR)
                && match self.g.tok(q + 1).kind() {
                    k::DOT | k::LP | k::LB | k::PATH => false,
                    k::LC => self.nostruct,
                    _ => true,
                };
            if let (Some(p), true, false) = (place, holds, simple) {
                let ty = self.ptr_to(p.ty, REF);
                self.tl.point(p.node, p.tk, ty);
                left = Left { node: std::mem::replace(&mut self.tl.val, NONE), place: false, at: 0 };
            }
        }
        left.at = self.tl.at();
        left
    }
    /// The operator at `tk` has both operands, the right one was read last: what they borrow is used here.
    pub(super) fn tl_operands(&mut self, left: Left, tk: u32) {
        let right = if self.tl.pend.is_none() { self.tl.val } else { NONE };
        self.tl.take_as(Look);
        self.tl.val = NONE;
        // A place that was read just now needs no second look.
        if left.node != NONE && !(left.place && self.tl.at() == left.at) {
            self.tl.put(Look, 0, tk, left.node, NONE);
        }
        if self.tl_holds(right) {
            self.tl.put(Look, 0, tk, right, NONE);
        }
    }
    /// The value `n` becomes a raw pointer at `tk`: that lends for no longer, but it is used here.
    pub(super) fn tl_made_raw(&mut self, n: u32, tk: u32) {
        if self.tl.pend.is_none() && self.tl_holds(n) {
            let val = (self.tl.val, self.tl.val_tk);
            self.tl.put(Look, 0, tk, n, NONE);
            (self.tl.val, self.tl.val_tk) = val;
        }
    }
    /// The same of an operator that turns out to be one of numbers, with a pointer to one: the left operand is the
    /// first of `Trail::given` from `given` on.
    pub(super) fn tl_arith(&mut self, given: usize, tk: u32) {
        let node = self.tl.given.get(given).copied().filter(|n| self.tl_holds(*n)).unwrap_or(NONE);
        self.tl.given.truncate(given);
        self.tl_operands(Left { node, place: false, at: 0 }, tk);
    }
    /// The operand is the `..b` of the struct `whole` of type `ty`, which takes these fields of it.
    pub(super) fn tl_base(&mut self, whole: u32, ty: Ty, fields: impl Iterator<Item = u32>) {
        let place = self.tl.pend.take();
        let (from, tk) = place.map_or((self.tl.val, self.tl.val_tk), |p| (p.node, p.tk));
        self.tl.val = NONE;
        if from == NONE {
            return;
        }
        for i in fields {
            let t = self.tl_type(ty, i);
            let n = self.tl.step(from, El::Field(i), t);
            if place.is_some() {
                self.tl.put(Use, 0, tk, n, t.bits());
            }
            if whole != NONE && self.tl.carries(n) {
                let to = self.tl.step(whole, El::Field(i), t);
                self.tl.put(Give, 0, tk, to, n);
            }
        }
    }
    /// It is done, and of this type.
    #[inline]
    pub(super) fn tl_done(&mut self, whole: u32, tk: u32, ty: Ty) {
        if self.tl_on && whole != NONE {
            self.tl.nodes[whole as usize].ty = ty;
            self.tl.flush();
            self.tl.made(whole, tk);
        }
    }
    /// The place that the operand is in, or its value: a pointer to it is made. One without lifetimes that nobody has
    /// given a place gets it here.
    pub(super) fn tl_placed(&mut self, ty: Ty) -> u32 {
        let n = self.tl.here();
        let place = self.tl.pend.is_some();
        // A value that was read from a place in one without a name, as in `*s.first()`, is no part of that any more.
        if n != NONE && (place || self.tl.is_temp(n) && self.tl.nodes[n as usize].par == NONE) {
            return n;
        }
        let ty = self.sh(ty);
        // What was read from a place last, as in `&(x + 1)` and `&{ x }`, is not in it any more.
        if n != NONE && self.life_slots(ty) != 0 {
            self.tl_value(ty);
            return self.tl.val;
        }
        // Else something would be missing in what is known of them.
        if self.life_slots(ty) != 0 {
            return NONE;
        }
        self.tl.root(El::Temp, ty)
    }
    /// The arguments of the call of `f` are read, in `given` from `from` on, whose types are at `gv`; its result is of
    /// type `ret`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_called(&mut self, f: Option<FnId>, gv: u32, from: usize, tk: u32, ret: Ty, said: u32) {
        self.tl.flush();
        if self.tl.formatted.0 != NONE && !self.g.full && f.is_some_and(|f| self.prints(f)) {
            self.tl_unformatted(from);
        }
        self.tl.formatted.0 = NONE;
        // No lifetime and no loan goes through it.
        let mut plain = |f: &FnId| {
            let f = *f;
            !self.g.full
                && said == 0
                && (self.g.fns[f].still
                    || self.holds_none(ret, false) && self.asks_little(f) && self.tl_lent_for(from, tk))
                && !self.by_named_bound(f)
                && !self.takes_fn(f, gv)
        };
        if let Some(f) = f.filter(&mut plain) {
            let none = self.tl.given.len() == from;
            self.tl.given.truncate(from);
            self.tl.flush();
            if !self.g.fns[f].derived() && !(none && self.promotable_fn(f)) {
                self.tl.came = (self.p, tk);
            }
            return self.tl.val = NONE;
        }
        if said != 0 && self.tl.block != 0 {
            self.tl.writes(said, self.g.skip_angles(said));
        }
        let to = self.tl.root(El::Temp, ret);
        let tl = &mut *self.tl;
        let at = tl.args.len() as u32;
        tl.args.extend_from_slice(&tl.given[from..]);
        tl.given.truncate(from);
        let args = (at, tl.args.len() as u32);
        self.tl.calls.push(Called { f, gv, args, to, said });
        let i = self.tl.calls.len() as u32 - 1;
        self.tl.put(Call, 0, tk, i, 0);
        self.tl.made(to, tk);
    }
    /// The fn item `f`, given the types `a`, becomes a pointer of type `ptr`: as if it was called with values of its
    /// parameters, of types `params`, and gave one of type `ret`.
    #[cold]
    pub(super) fn tl_reified(&mut self, f: FnId, a: Ty, params: &[Ty], ret: Ty, ptr: Ty) {
        self.tl.flush();
        self.tl.val = NONE;
        if params
            .iter()
            .chain([&ret])
            .all(|t| self.life_slots(*t) == 0 && !self.is_var(*t))
        {
            return;
        }
        let (gv, types) = (self.ltl.len() as u32, self.elems(a));
        self.ltl.extend(types);
        let (at, tk) = (self.tl.args.len() as u32, self.p - 1);
        for t in params {
            let n = self.tl.root(El::Temp, *t);
            self.tl.args.push(n);
        }
        let to = self.tl.root(El::Temp, ret);
        let args = (at, self.tl.args.len() as u32);
        self.tl.calls.push(Called { f: Some(f), gv, args, to, said: 0 });
        self.tl.put(Call, 0, tk, self.tl.calls.len() as u32 - 1, 0);
        let n = self.tl.root(El::Temp, ptr);
        self.tl.put(Item, REIFIED, tk, n, to);
        self.tl.pointed.push(self.tl.calls.len() as u32 - 1);
        self.tl.made(n, tk);
    }
    /// Of an argument of a format string, which is of type `ty`: the pointer that is kept until all arguments are
    /// there. `busy`: one that follows calls something, and could conflict with a pointer to a variable.
    pub(super) fn tl_format_arg(&mut self, ty: Ty, busy: bool) -> u32 {
        self.tl.flush();
        let n = self.tl.shown;
        if n != NONE {
            if !busy {
                return NONE;
            }
            let to = self.ptr_to(ty, REF);
            self.tl.point(n, self.p - 1, to);
        }
        std::mem::replace(&mut self.tl.val, NONE)
    }
    /// The value of a `format_args!` with these arguments, places and values: it points to each, and to an array
    /// without a name that lives as they do, longer than the statement if `ext`.
    pub(super) fn tl_formatted(&mut self, args: &[u32], ext: bool, tk: u32) {
        if args.is_empty() {
            return self.tl.val = NONE;
        }
        let from = self.tl.at();
        let array = self.tl.root(El::Temp, t::BOOL);
        let ty = self.g.adts[self.lang_adt(La::ARGUMENTS)].ty;
        let to = self.tl.root(El::Temp, ty);
        let mut how = HOLDS;
        for n in args.iter().copied().chain([array]) {
            let ty = self.ptr_to(self.tl.nodes[n as usize].ty, REF);
            self.tl.point(n, tk, ty);
            self.tl.put(Item, how, tk, to, self.tl.val);
            how = HOLDS_TOO;
        }
        if ext {
            self.tl.lasts(array);
        } else {
            self.tl.passing(array);
        }
        self.tl.formatted = (to, from, self.tl.at());
        self.tl.made(to, tk);
    }
    /// Is it one of the fns of the library that the macros give a `format_args!` to, and which keep nothing of it?
    fn prints(&self, f: FnId) -> bool {
        let (g, f) = (self.g, &self.g.fns[f]);
        g.in_lib(f.module) && matches!(g.name(f.name), "write_fmt" | "_print" | "_eprint" | "panic_fmt" | "format")
    }
    /// The value of a `format_args!` goes right into a call that keeps nothing, as in `println!` and mostly in
    /// `write!`: then it need not be written what it holds. Not if another argument may change that.
    fn tl_unformatted(&mut self, from: usize) {
        let (n, first, last) = self.tl.formatted;
        let tl = &mut *self.tl;
        let Some(i) = tl.given[from..]
            .iter()
            .position(|x| *x == n)
            .filter(|_| last == tl.l.len() as u32)
        else {
            return;
        };
        let (before, of) = tl.l.split_at(first as usize);
        let root = |n: u32| tl.nodes[n as usize].root;
        for g in tl.given[from..].iter().filter(|x| **x != n && **x != NONE) {
            // What it is lent of was written shortly before.
            let lent = before.iter().rev().take(16).find(|e| e.k == Lend && e.node == *g);
            if lent.is_none_or(|e| of.iter().any(|x| x.k == Lend && root(x.ty) == root(e.ty))) {
                return;
            }
        }
        tl.l.truncate(first as usize);
        tl.given[from + i] = NONE;
    }
    /// All arguments are there: `held` are read.
    pub(super) fn tl_format_read(&mut self, held: &[u32], tk: u32) {
        for n in held {
            if *n != NONE && self.tl.carries(*n) {
                let ty = self.tl.nodes[*n as usize].ty;
                self.tl.put(Look, 0, tk, *n, ty.bits());
            }
        }
    }
    /// The value read last is what was at `n`, and its own now: what `x?` gives is not in `x` any more, which has
    /// moved.
    pub(super) fn tl_taken_out(&mut self, n: u32, tk: u32, ty: Ty) {
        if self.tl.is_temp(n) {
            return self.tl.made(n, tk);
        }
        let to = self.tl.root(El::Temp, ty);
        if self.tl_holds(n) {
            self.tl.put(Give, 0, tk, to, n);
        }
        self.tl.made(to, tk);
    }
    /// The `Result` in `n`, of type `ty`, has a `?` behind it: a way of its own on which the fn returns the error, if
    /// that can hold a borrow.
    #[inline]
    pub(super) fn tl_error_out(&mut self, n: u32, tk: u32, ty: Ty) {
        let err = {
            let gv = self.app_args(ty);
            self.sh(self.ltl[gv as usize + 1])
        };
        if self.life_slots(err) != 0 && !self.cx.iter().any(|c| c.label >= TRYBIKE) {
            self.tl_error_way(n, tk, ty, err);
        }
    }
    #[cold]
    #[inline(never)]
    fn tl_error_way(&mut self, n: u32, tk: u32, ty: Ty, err: Ty) {
        let to = self.sh(self.ret);
        let Some(a) = self.adt_of(ty).filter(|a| self.adt_of(to) == Some(*a)) else {
            return;
        };
        let field = El::Field(self.g.variants[self.g.adts[a].variants as usize + 1].fields);
        let into = {
            let gv = self.app_args(to);
            self.sh(self.ltl[gv as usize + 1])
        };
        self.tl.put(Match, 0, tk, 0, 0);
        let from = self.tl.step(n, field, err);
        self.tl.made(from, tk);
        if self.same(err, into) != Answer::Yes {
            // `From::from`, which `question0` calls without noting it.
            let gv = self.ltl.len() as u32;
            self.ltl.extend([into, err]);
            let at = self.tl.given.len();
            self.tl.given.push(from);
            self.tl_called(Some(self.g.traits[self.lang_tr(La::CFROM)].f0), gv, at, tk, into, 0);
        }
        let whole = self.tl.root(El::Temp, to);
        let part = self.tl.step(whole, field, into);
        self.tl.give(part);
        self.tl.made(whole, tk);
        self.tl.give(NONE);
        self.tl.put(Stop, 1, tk, 0, 0);
        self.tl.put(Arm, 0, tk, 0, 0);
        self.tl.put(Join, 0, tk, 0, 0);
    }
    /// The operator at `tk` calls the fn of trait `tr` with the operands from `from` on. An operand that is changed may
    /// take what the other one holds.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_operator(&mut self, tr: TraitId, gv: u32, from: usize, tk: u32, ret: Ty) {
        let none = self.tl.given[from..].iter().all(|n| *n == NONE);
        if none {
            return self.tl.given.truncate(from);
        }
        self.tl_called(Some(self.g.traits[tr].f0), gv, from, tk, ret, 0);
    }
    /// A fn, whose arguments are those from `from` on, uses the pointers among them only while it runs. If they were
    /// made for it, and nothing between that and the call could conflict with them, they need not be written: this
    /// takes them back.
    fn tl_lent_for(&mut self, from: usize, call: u32) -> bool {
        self.tl.flush();
        if self.tl.quiet != 0 {
            return false;
        }
        let mut left = 0;
        for n in &self.tl.given[from..] {
            if *n == NONE {
                continue;
            }
            let t = self.tl.nodes[*n as usize].ty;
            if !t.is_prim() && !self.holds_none(t, true) {
                return false;
            }
            left += (mods(self.sh(t)) != 0) as u32;
        }
        if left == 0 {
            return true;
        }
        let round = !self.loopstack.is_empty();
        let tl = &*self.tl;
        let given = |n: u32| n != NONE && tl.given[from..].contains(&n);
        // Back to the first of them. `since`: what is done after event `i`, and to which variables; `change`: where the
        // only pointer for a change is made.
        let (mut i, mut n, mut change) = (tl.l.len(), 0, NONE as usize);
        let mut since = [(NONE, Way::Read); 8];
        let holds = |r: u32| {
            let t = tl.nodes[r as usize].ty;
            !t.is_prim() && (t == Ty::NONE || t.is_local() || self.g.life_slots(t) != 0)
        };
        // What is behind a pointer may be any variable that something was lent of, in a loop also later in its text.
        let behind = |r: u32| round || tl.own != 0 || tl.nodes[r as usize].lent;
        while left != 0 {
            if i == 0 || n == since.len() {
                return false;
            }
            i -= 1;
            let e = &tl.l[i];
            let later = &since[..n];
            since[n] = match e.k {
                Lend if given(e.node) => {
                    left -= 1;
                    let of = tl.nodes[e.ty as usize].root;
                    let far = holds(of);
                    match i.checked_sub(1).map(|j| &tl.l[j]) {
                        Some(m) if m.k == Mut && m.node == e.ty => {
                            // Until the call begins it may be read, if the call is one of a method.
                            let conflicts = |x: &(u32, Way)| {
                                if x.0 == of {
                                    m.x == 0 || x.1 != Way::Read
                                } else {
                                    x.1 == Way::Hold || holds(x.0) || far && behind(x.0)
                                }
                            };
                            if change != NONE as usize || later.iter().any(conflicts) {
                                return false;
                            }
                            i -= 1;
                            change = i;
                            (of, Way::Lend)
                        }
                        _ => {
                            if later
                                .iter()
                                .any(|x| matches!(x.1, Way::Move | Way::Lend) && (x.0 == of || far && behind(x.0)))
                            {
                                return false;
                            }
                            (of, Way::Share)
                        }
                    }
                }
                Use if e.ty >= t::NPRIM => {
                    // The type may be known better by now, or still be that of any number: `let i = 0`.
                    let ty = self.sh(Ty::of_bits(e.ty));
                    let number = ty.is_prim() || matches!(self.lk_any(ty), Lt::IntVar | Lt::FloatVar);
                    let pointer = mods(ty) != 0 || ty.is_local() || ty == Ty::NONE;
                    if number {
                        (tl.nodes[e.node as usize].root, Way::Read)
                    } else if !pointer {
                        (tl.nodes[e.node as usize].root, Way::Move)
                    } else {
                        // One that is copied: it may be to anything.
                        if !given(e.node) || later.iter().any(|x| matches!(x.1, Way::Move | Way::Lend)) {
                            return false;
                        }
                        left -= 1;
                        (tl.nodes[e.node as usize].root, Way::Hold)
                    }
                }
                Use | Look | Ref => (tl.nodes[e.node as usize].root, Way::Read),
                Ends => continue,
                _ => return false,
            };
            n += 1;
        }
        let tl = &mut *self.tl;
        // They stand for numbers of events.
        let last = [&tl.within, &tl.bounded].map(|l| l.last().map_or(0, |x| x.2));
        if last.iter().any(|to| *to > i as u32) || tl.at_pats.last().is_some_and(|x| x.1 >= i as u32) {
            return false;
        }
        if change != NONE as usize && std::mem::take(&mut tl.l[change].x) != 0 {
            tl.begun.push((tl.l[change].tk, call));
        }
        let mut to = i;
        for j in i..tl.l.len() {
            if tl.l[j].k == Lend {
                continue;
            }
            tl.l[to] = tl.l[j];
            to += 1;
        }
        tl.l.truncate(to);
        true
    }
    /// The closure at `tk`, which ends at the event `end`, is of type `ty`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_closure(&mut self, end: usize, tk: u32, ty: Ty) {
        let n = self.tl.root(El::Temp, ty);
        if let Some(e) = self.tl.l.get_mut(end).filter(|e| e.k == ClosureEnd) {
            self.tl.closed.push((n, e.node));
            (e.node, e.ty) = (n, ty.bits());
        }
        self.tl.made(n, tk);
    }
    /// The closure that has just been read, if it is one, is told its type by a cast.
    pub(super) fn tl_clo_told(&mut self) {
        if self.tl.l.last().is_none_or(|e| e.k != ClosureEnd) {
            return;
        }
        let mut deep = 0;
        let begin = self.tl.l.iter().rev().find(|e| {
            deep += (e.k == ClosureEnd) as i32 - (e.k == Closure) as i32;
            deep == 0
        });
        let Some(own) = begin.map(|e| e.node) else { return };
        for a in self.tl.asked.iter_mut().filter(|a| a.0 == own && a.2 == ALONE) {
            a.2 = 0;
        }
    }
    /// The value read last becomes one of type `ty`, which is written at `q` if that names lifetimes.
    pub(super) fn tl_cast(&mut self, ty: Ty, q: u32, lent: bool) {
        self.tl.flush();
        let (from, tk) = (self.tl.val, self.tl.val_tk);
        if from == NONE {
            return;
        }
        if ty.is_prim() {
            // The number is a new value, not the one that was cast.
            self.tl.val = NONE;
            return;
        }
        let n = self.tl.root(El::Temp, ty);
        self.tl.put(Give, 1 + lent as u8, tk, n, from);
        self.tl.told(n, q);
        self.tl.made(n, tk);
    }
    /// Where the type from `q` to the cursor begins if it names lifetimes, else 0.
    #[cold]
    /// The arguments in the path of a constructor that ends at `p`, `S::<&'a u8>(..)` or `E::<&'a u8>::V(..)`, if they
    /// name lifetimes, or its `Self`: `n` has the type.
    #[inline]
    pub(super) fn tl_ctor(&mut self, n: u32, p: u32) {
        let gt = |t: u32| matches!(t, k::GT | k::SHR);
        if !self.tl_on || n == NONE {
            return;
        }
        let q = if self.g.tok(p - 2) == k::PATH && !gt(self.g.tok(p - 1)) {
            p - 2
        } else {
            p
        };
        if gt(self.g.tok(q - 1)) || self.g.tok(q - 1) == kw(s::SELFTY) {
            self.tl_ctor_said(n, q);
        }
    }
    #[cold]
    #[inline(never)]
    fn tl_ctor_said(&mut self, n: u32, p: u32) {
        let mut list = p - 1;
        if self.g.tok(list) == kw(s::SELFTY) {
            if self.life_slots(self.tl.nodes[n as usize].ty) == 0 {
                return;
            }
        } else {
            list = super::lifetimes::own_list(self.g, p);
            if self.g.tok(list - 1) != k::PATH || self.tl_named(list) == 0 {
                return;
            }
        }
        self.tl.flush();
        self.tl.writes(list, p);
        self.tl.put(Told, super::constlife::WRITTEN, list, n, list);
    }
    pub(super) fn tl_named(&self, q: u32) -> u32 {
        if (q..self.p).any(|i| self.g.tok(i).kind() == k::LIFE && self.g.tok(i).payload() != s::UNDERSCORE) {
            q
        } else {
            0
        }
    }
    /// The last variable is bound at `tk`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_let(&mut self, tk: u32, ty: Ty, k: K) {
        let i = self.vars.len() as u32 - 1;
        self.tl.flush();
        let node = self.tl.var(i, tk, ty);
        // Those of the fn are in `Trail::params`.
        if k == Param && self.tl.own == 0 {
            return;
        }
        self.tl.put(k, 0, tk, node, ty.bits());
        if k == Let {
            self.tl.give(node);
        }
    }
    /// The variables bound since `mark` are at their end.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_dead(&mut self, mark: usize) {
        let first = self.tl_first(mark);
        let tk = self.p.max(1) - 1;
        let mut to = self.tl.nodes.len() as u32;
        // Not those of a `let` around it that is being read.
        let open = self.tl.init.0;
        let mut kept = vec![];
        while let Some((n, _)) = self.tl.longer.pop_if(|x| x.1 .1 as usize >= mark && x.1 .0 > open) {
            kept.push(n);
        }
        // What a `let` keeps ends behind its variables and before those of earlier ones.
        kept.sort_unstable_by(|a, b| b.cmp(a));
        for n in kept {
            if let Some(from) = first.map(|x| x.max(n)).filter(|x| *x < to) {
                self.tl.put(Dead, 0, tk, from, to);
                to = from;
            }
            let mut from = self.tl.brief.len() as u32;
            self.tl.brief.push(n);
            self.tl.passed(&mut from, tk);
        }
        if let Some(from) = first.filter(|x| *x < to) {
            self.tl.put(Dead, 0, tk, from, to);
        }
    }
    /// The first of the variables bound since `mark`.
    fn tl_first(&mut self, mark: usize) -> Option<u32> {
        // The first one: what its name stood for before the next one of that name, or stands for now.
        let bound = |i: usize| {
            let sym = self.undo[i].0;
            self.undo[i + 1..]
                .iter()
                .find(|x| x.0 == sym)
                .map_or(self.scope[sym as usize], |x| x.1)
        };
        // A `macro_rules!` is there too, under no name.
        let Some(v) = (mark..self.undo.len())
            .filter(|i| self.undo[*i].0 as usize != self.g.nsym.peek())
            .map(bound)
            .find(|v| *v != 0)
        else {
            return None;
        };
        let from = *self.tl.vars.get(v as usize - 1).filter(|n| **n != NONE)?;
        self.tl.flush();
        // The value of the block is a part of something: only that part is still needed when its variables end.
        let part = self.tl.val;
        if part != NONE && self.tl.nodes[part as usize].par != NONE && self.tl.carries(part) {
            let (ty, tk) = (self.tl.nodes[part as usize].ty, self.tl.val_tk);
            let n = self.tl.root(El::Temp, ty);
            self.tl.give(n);
            self.tl.made(n, tk);
        }
        Some(from)
    }
    /// The pattern before the cursor binds `name`.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_bind(&mut self, name: u32, ty: Ty, mode: u32) {
        let tk = self.p - 1;
        // Another alternative has bound it?
        let old = (self.bind_base..self.undo.len()).any(|i| self.undo[i].0 == name);
        let node = if old {
            self.tl.vars[self.scope[name as usize] as usize - 1]
        } else {
            let ty = if mode == 0 {
                ty
            } else {
                let t = self.sh(ty);
                self.ptr_to(t, mode)
            };
            self.tl.var(self.vars.len() as u32, tk, ty)
        };
        let (pp, sc) = (self.tl.pp, self.tl.sc);
        if mode != 0 {
            let r = self.tl.nodes[pp as usize].root;
            self.tl.nodes[r as usize].lent = true;
            // `&mut 1` is not there for ever, `&mut []` is.
            if mode == MUTREF && self.tl.forever.contains(&r) && !self.is_empty_array(self.tl.nodes[r as usize].ty) {
                self.tl.forever.retain(|x| *x != r);
                if let Some(init) = self.tl.keeper.take() {
                    self.tl.kept_by_let(init);
                }
            }
            // A value without a name that nothing keeps ends with the statement, and then this pointer to it is bad.
            if self.tl.nodes[r as usize].el == El::Value && !sc.param {
                self.tl_scrut_ends_too(r);
            }
        }
        let all = pp == sc.node && mode == 0 && !matches!(self.tl.nodes[pp as usize].el, El::Value);
        self.tl
            .put(Bind, mode as u8 | if sc.param { OF_PARAM } else { 0 }, if all { sc.tk } else { tk }, node, pp);
    }
    fn is_empty_array(&self, ty: Ty) -> bool {
        matches!(self.lk_any(ty), Lt::Array(_, n) if n.number() == Some(0))
    }
    /// The name that a slice pattern has at the cursor is for these elements of an array, or for some of a slice.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_rest(&mut self, l: Option<std::ops::Range<u32>>, i: u32, others: u32) {
        let Some(l) = l else {
            self.tl.ranges.push((i, others - i));
            return self.tl.part(El::Tail(self.tl.ranges.len() as u32 - 1));
        };
        self.tl.ranges.push((l.start, l.end));
        self.tl.part(El::Rest(self.tl.ranges.len() as u32 - 1));
        self.tl.rests.push(self.tl.pp);
    }
    /// The operand, of type `ty`, is taken apart by a pattern. `st`: where it begins, if it has no place.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_scrut(&mut self, ty: Ty, st: u32, param: bool) {
        let p = self.tl.pend.take();
        self.tl.keeper = None;
        // A value without a name that is taken apart is a place too.
        let (tk, node) = match p {
            Some(p) => (p.tk, p.node),
            None => {
                let n = self.tl.root(El::Value, ty);
                self.tl.give(n);
                if !param && self.lasting(st, false) {
                    self.tl.forever.push(n);
                }
                (st, n)
            }
        };
        let root = self.tl.nodes[node as usize].root as usize;
        if self.tl.nodes[root].el == El::Temp {
            self.tl.nodes[root].el = El::Value;
            // `CONST[1]` is an element of what is there for ever.
            if !param && p.is_some() && self.lasting(st, false) {
                self.tl.forever.push(root as u32);
            }
        }
        self.tl.put(Scrut, 0, tk, node, ty.bits());
        self.tl_back(Sc { node, tk, param });
    }
    /// The type of what the pattern at the cursor, or the one around it, is for.
    #[cold]
    pub fn taken_apart(&self) -> Option<Ty> {
        let ty = self.tl.nodes.get(self.tl.sc.node as usize)?.ty;
        (self.tl_on && ty != Ty::NONE && !self.is_var(ty)).then_some(ty)
    }
    /// If that is a value to be dropped, or in one as `*c.borrow()` is, then with the statement.
    pub(super) fn tl_scrut_ends(&mut self, ty: Ty) {
        let n = self.tl.nodes[self.tl.sc.node as usize].root;
        let x = &self.tl.nodes[n as usize];
        let ty = if n == self.tl.sc.node { ty } else { x.ty };
        if x.el == El::Value
            && self.nd(self.sh(ty))
            && !self.tl.forever.contains(&n)
            && !self.tl.brief.contains(&n)
            && !self.tl.kept.contains(&n)
        {
            self.tl.brief.push(n);
        }
    }
    /// The same for `n`, one that needs no drop: this is said only if a pattern borrows it.
    #[cold]
    fn tl_scrut_ends_too(&mut self, n: u32) {
        let tl = &mut *self.tl;
        let kept = tl.nodes[n as usize].way & LASTS != 0 && tl.longer.iter().any(|x| x.0 == n);
        if !kept && tl.quiet == 0 && ![&tl.forever, &tl.brief, &tl.kept].iter().any(|l| l.contains(&n)) {
            tl.brief.push(n);
        }
    }
    /// The next pattern is for that again.
    pub(super) fn tl_back(&mut self, sc: Sc) {
        (self.tl.sc, self.tl.pp) = (sc, sc.node);
    }
    /// The pattern tests what is at its place.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_look(&mut self) {
        let n = self.tl.pp;
        let named = !matches!(self.tl.nodes[self.tl.nodes[n as usize].root as usize].el, El::Value);
        self.tl
            .put(Test, 0, if named { self.tl.sc.tk } else { self.p }, n, t::UNIT.bits());
    }
    /// What is at the place of the pattern is taken, to be assigned to something.
    #[cold]
    #[inline(never)]
    pub(super) fn tl_take(&mut self) {
        let (tk, n) = (self.tl.sc.tk, self.tl.pp);
        self.tl.put(Use, 0, tk, n, NONE);
    }
    /// Does a use of a value of this type move it?
    pub(super) fn moves_out(&mut self, ty: Ty) -> bool {
        if ty.is_prim() || ty == Ty::NONE {
            return false;
        }
        if mods(ty) != 0 {
            return self.g.deref(ty).0 == MUTREF;
        }
        let i = ty.bits() as usize;
        match self.tl.moves.get(i) {
            1 => return false,
            2 => return true,
            _ => {}
        }
        let r = self.builtin(COPY, ty) == Answer::No;
        // A parameter is `Copy` in one body and not in another.
        if !self.g.hasp(ty) {
            *self.tl.moves.at(i) = 1 + r as u8;
        }
        r
    }
    /// Has this type no values, as seen from here?
    pub(super) fn valueless(&mut self, ty: Ty) -> bool {
        if ty == t::NEVER {
            return true;
        }
        if mods(ty) != 0 {
            return false;
        }
        let i = ty.bits() as usize;
        if self.tl.none.get(i) == 1 {
            return false;
        }
        // Nearly all have some whoever looks.
        if self.none_from(ty, NONE) {
            return self.has_none(ty);
        }
        *self.tl.none.at(i) = 1;
        false
    }
}
/// The left operand of an operator while the right one is read, see `Fx::tl_left`.
#[derive(Clone, Copy, Default)]
pub struct Left {
    /// What borrows, or `NONE`; is it a place?
    node: u32,
    place: bool,
    /// The number of events there were then.
    at: u32,
}
/// Is `p..end` a path that by its name leads to a tuple struct or variant, as `Some`?
pub(super) fn names_tuple(g: &G, p: u32, end: u32) -> bool {
    let last = g.tok(end - 1);
    p < end
        && last.kind() == k::IDENT
        && g.name(last.payload()).starts_with(char::is_uppercase)
        && (p..end).all(|q| matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH))
}
