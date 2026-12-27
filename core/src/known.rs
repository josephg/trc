//! Operations that panic or overflow for certain because of what variables hold: `let y = 0; 1 / y`. rustc finds them
//! by propagating constants through its MIR, and denies them (`unconditional_panic`, `arithmetic_overflow`). Here each
//! operation asks, when it is written, what its operands were last set to. Only if that would fail is the body looked
//! at: was it surely that value? In doubt nothing is said.
use crate::fx::Fx;
use crate::glob::{t, Ty, G};
use crate::ir::{fold, op, ri, rk, Ref, ADDR, BIG, IMM, LOC, MEM, NOREF, TMP};
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::load::X0;
use crate::mac::CTX;

/// Such an operation: instruction `at`, written at token `q`, of `a` and `b`, which hold `x` and `y`; `a` is `NOREF` if
/// it does not matter.
pub struct Odd {
    at: u32,
    q: u32,
    op: u8,
    ty: Ty,
    a: Ref,
    b: Ref,
    x: i64,
    y: i64,
}

/// How many variables one is a copy of another.
const CHAIN: usize = 3;
/// How many operations on constants are followed.
const SUM: usize = 30;

impl Fx<'_> {
    /// What `r` was last set to, wherever that was.
    #[inline]
    fn last_set(&self, mut r: Ref) -> Option<i64> {
        for _ in 0..CHAIN {
            if rk(r) != LOC {
                break;
            }
            let i = self.b.insts.get((self.b.locals[ri(r)].last_mod as usize).wrapping_sub(1))?;
            if i.op != op::SET || i.a as usize != ri(r) {
                return None;
            }
            r = i.b;
        }
        self.b.cval(r).or_else(|| self.folded(r, SUM))
    }
    /// What operations on constants give, whose type is not known yet: `2 * 3 + 1`. As wide as constants are here.
    fn folded(&self, r: Ref, left: usize) -> Option<i64> {
        if rk(r) != TMP || r == NOREF || left == 0 {
            return self.b.cval(r);
        }
        let i = &self.b.insts[ri(r)];
        match i.op {
            op::MUL..=op::SHR => {
                let y = self.folded(i.b, left - 1)?;
                fold(i.op, self.folded(i.a, left - 1)?, y, 8 | 7)
            }
            op::NEG => fold(op::SUB, 0, self.folded(i.a, left - 1)?, 8 | 7),
            _ => None,
        }
    }
    /// The next instruction is the checked operation `o` of `a` and `b`.
    #[inline]
    pub(super) fn may_fail(&mut self, o: u8, ty: Ty, a: Ref, b: Ref) {
        let alone = matches!(o, op::DIV | op::REM | op::SHL | op::SHR);
        if rk(b) != LOC && rk(a) != LOC && !alone && !ty.is_local() {
            return;
        }
        let Some(y) = self.last_set(b) else { return };
        // `x / 2` and `x << 3` are always right.
        if alone && (1..8).contains(&y) {
            return;
        }
        let x = self.last_set(a);
        if x.is_none() && !alone {
            return;
        }
        let kd = self.kind(ty);
        // Of a type that is not known yet: what fits the smallest ones fits all.
        let fits = |v: i64| {
            if kd != 0 {
                fold(o, v, y, kd).is_some()
            } else {
                fold(o, v, y, 0).is_some() && fold(o, v, y, 4).is_some()
            }
        };
        if alone && !fits(1) {
            // Whatever is divided or shifted.
            self.odd(o, ty, NOREF, b, 1, y);
        } else if x.is_some_and(|x| !fits(x)) {
            self.odd(o, ty, a, b, x.unwrap(), y);
        }
    }
    /// The next instruction checks that index `a` is below `b`.
    #[inline]
    pub(super) fn may_miss(&mut self, a: Ref, b: Ref) {
        if rk(a) != LOC && rk(b) != LOC {
            return;
        }
        let (Some(x), Some(y)) = (self.last_set(a), self.last_set(b)) else {
            return;
        };
        if x as u64 >= y as u64 {
            self.odd(op::CHKIDX, t::USIZE, a, b, x, y);
        }
    }
    #[cold]
    #[inline(never)]
    fn odd(&mut self, op: u8, ty: Ty, a: Ref, b: Ref, x: i64, y: i64) {
        let q = self.p - 1;
        if self.doubts_here(q) {
            self.room
                .odds
                .push(Odd { at: self.room.b.insts.len() as u32, q, op, ty, a, b, x, y });
        }
    }
    /// The body is complete whose operations are in `odds` from `from` on: those that fail for certain go to `sures`.
    #[cold]
    #[inline(never)]
    pub(super) fn settle_odds(&mut self, from: usize) {
        for i in self.odds.split_off(from) {
            let vars = [i.a, i.b].iter().filter(|r| rk(**r) == LOC && **r != NOREF).count()
                - (i.a == i.b && rk(i.b) == LOC) as usize;
            let sure = |r: Ref| r == NOREF || self.set_once(r, i.at as usize, CHAIN);
            if sure(i.a) && sure(i.b) && self.gets_to(i.at as usize) && told(self.g, i.q, vars, i.a == NOREF) {
                self.sures.push((i.q, i.op, i.ty, i.x, i.y));
            }
        }
    }
    /// Does operand `r` of instruction `at` have the value for certain that `last_set` gave?
    fn set_once(&self, r: Ref, at: usize, left: usize) -> bool {
        if rk(r) != LOC {
            return true;
        }
        left != 0
            && self.b.locals[ri(r)].flags & MEM == 0
            && self
                .setter(r, at)
                .is_some_and(|def| self.set_once(self.b.insts[def].b, def, left - 1))
    }
    /// What sets variable `r` for its use in instruction `at`, if nothing else can. As in rustc: it is set once, or in
    /// the same block.
    fn setter(&self, r: Ref, at: usize) -> Option<usize> {
        if self.b.params.contains(&(ri(r) as u32)) {
            return None;
        }
        let sets = |i: &crate::ir::Inst| i.op == op::SET && i.a as usize == ri(r);
        let def = self.b.insts[..at].iter().rposition(sets)?;
        let near = || {
            self.b.insts[def..at]
                .iter()
                .all(|i| matches!(i.op, op::SET | op::NOP | op::CAST | op::EQ..=op::GE | op::NOT))
        };
        (self.b.insts.iter().filter(|i| sets(i)).count() == 1 || near()).then_some(def)
    }
    /// Is it sure that rustc gets to `at` when it follows what is known? It takes only one way at a branch on that.
    fn gets_to(&self, at: usize) -> bool {
        let (mut here, mut led) = (true, vec![]);
        for (p, i) in self.b.insts[..at].iter().enumerate() {
            match i.op {
                op::LABEL => here |= led.contains(&i.a),
                _ if !here => {}
                op::JMP => {
                    led.push(self.target(i.a));
                    here = false;
                }
                op::BRT | op::BRF => match self.value(i.a, p, 8) {
                    Some(v) if (v != 0) == (i.op == op::BRT) => {
                        led.push(self.target(i.b));
                        here = false;
                    }
                    Some(_) => {}
                    None if self.from_consts(i.a, p, 8) && self.leads_past(p, at) => return false,
                    None => led.push(self.target(i.b)),
                },
                op::RET | op::RETG | op::TRAP => here = false,
                op::CALL | op::CALLG if i.ty == t::NEVER => here = false,
                _ => {}
            }
        }
        here
    }
    /// The label that a jump to `l` leads to.
    fn target(&self, mut l: u32) -> u32 {
        while self.b.labels[l as usize].alias != 0 {
            l = self.b.labels[l as usize].alias;
        }
        l
    }
    /// The value that `r` has for certain in instruction `at`, if only plain operations on numbers lead to it.
    fn value(&self, r: Ref, at: usize, left: usize) -> Option<i64> {
        if r == NOREF || left == 0 {
            return None;
        }
        match rk(r) {
            LOC if self.b.locals[ri(r)].flags & MEM == 0 => {
                let def = self.setter(r, at)?;
                self.value(self.b.insts[def].b, def, left - 1)
            }
            TMP => {
                let i = &self.b.insts[ri(r)];
                match i.op {
                    op::MUL..=op::GE => {
                        let (x, y) = (self.value(i.a, ri(r), left - 1)?, self.value(i.b, ri(r), left - 1)?);
                        let ty = self.sh(i.ty);
                        // A number that nothing says the type of is an `i32`.
                        fold(i.op, x, y, self.kind(if ty.is_local() { t::I32 } else { ty }))
                    }
                    op::NOT if i.ty == t::BOOL => Some((self.value(i.a, ri(r), left - 1)? == 0) as i64),
                    _ => None,
                }
            }
            _ => self.b.cval(r),
        }
    }
    /// May what is from the branch `p` on leave without getting to `at`?
    fn leads_past(&self, p: usize, at: usize) -> bool {
        let between = &self.b.insts[p..at];
        let meets = |l: u32| {
            let l = self.target(l);
            between.iter().any(|i| i.op == op::LABEL && i.a == l)
        };
        between.iter().any(|i| match i.op {
            op::BRT | op::BRF => !meets(i.b),
            op::JMP => !meets(i.a),
            op::RET | op::RETG | op::TRAP => true,
            _ => false,
        })
    }
    /// May rustc know what `r` is in instruction `at`?
    fn from_consts(&self, r: Ref, at: usize, left: usize) -> bool {
        if r == NOREF || left == 0 {
            return true;
        }
        match rk(r) {
            IMM | BIG => true,
            // Not what a call has put there or may have changed.
            ADDR => !self.b.insts[..at]
                .iter()
                .any(|i| matches!(i.op, op::CALL | op::CALLG) && self.call_has(i, r)),
            LOC => self
                .setter(r, at)
                .is_some_and(|def| self.from_consts(self.b.insts[def].b, def, left - 1)),
            TMP => {
                let i = &self.b.insts[ri(r)];
                match i.op {
                    op::MUL..=op::GE => {
                        self.from_consts(i.a, ri(r), left - 1) && self.from_consts(i.b, ri(r), left - 1)
                    }
                    op::NEG
                    | op::NOT
                    | op::WNEG
                    | op::CAST
                    | op::LOAD
                    | op::FIELD
                    | op::PADD
                    | op::ISVAR
                    | op::DISC => self.from_consts(i.a, ri(r), left - 1),
                    op::CALL | op::CALLG => false,
                    _ => true,
                }
            }
            _ => true,
        }
    }
    /// Has call `i` the operand `r`, or does it write its result there?
    fn call_has(&self, i: &crate::ir::Inst, r: Ref) -> bool {
        let at = i.b as usize;
        self.b.extra[at + 1..at + 2 + (self.b.extra[at] & crate::ir::NARGS) as usize].contains(&r)
    }
}
/// The operation that ends at `z` is of `vars` variables. Is it written without a call, whose result rustc does not
/// know, and what they are set to as well? `right`: only the right operand matters.
fn told(g: &G, z: u32, vars: usize, right: bool) -> bool {
    let mut from = if g.tok(z).kind() == k::RB {
        crate::lint::open(g, z) + 1
    } else {
        crate::lint::begins(g, z)
    };
    // The arguments before it are nothing to it.
    let mut q = z;
    while q > from {
        q = match g.tok(q).kind() {
            k::RP | k::RB | k::RC => crate::lint::open(g, q),
            k::COMMA => {
                from = q + 1;
                break;
            }
            _ => q,
        } - 1;
    }
    let divides = |q: &u32| {
        matches!(g.tok(*q).kind(), k::SLASH | k::PCT | k::SHL | k::SHR | k::DIVEQ | k::REMEQ | k::SHLEQ | k::SHREQ)
    };
    if right {
        from = (from..z).rev().find(divides).map_or(from, |q| q + 1);
    }
    if (from..z).any(|q| g.tok(q + 1).kind() == k::LP && matches!(g.tok(q).kind(), k::IDENT | k::GT | k::BANG)) {
        return false;
    }
    let mut names: Vec<(u32, u32)> = (from..=z)
        .map(|q| (g.tok(q), q))
        .filter(|(t, _)| t.kind() == k::IDENT)
        .collect();
    names.sort_unstable();
    names.dedup_by_key(|x| x.0);
    let mut found = 0;
    for (n, at) in names {
        let Some(q) = declared(g, at, n) else { continue };
        if calls(g, q) {
            return false;
        }
        found += 1;
    }
    found >= vars
}
/// Behind the name in the last `let n` or `let mut n` before `q` in the same fn.
fn declared(g: &G, from: u32, n: u32) -> Option<u32> {
    let mut q = from;
    loop {
        q -= 1;
        let t = g.tok(q);
        if t == kw(s::FN) || matches!(t.kind(), k::EOF) {
            // An argument of a macro, as of `println!`, is a copy in its expansion: the `let` is where it is written.
            let written = if from < X0 { CTX } else { g.sidew(from) };
            return if written & CTX == 0 {
                declared(g, written, n)
            } else {
                None
            };
        }
        if t == n && (g.tok(q - 1) == kw(s::LET) || g.tok(q - 1) == kw(s::MUT) && g.tok(q - 2) == kw(s::LET)) {
            return Some(q + 1);
        }
    }
}
/// Is there a call, or a macro that may be one, from `q` to the end of the statement?
fn calls(g: &G, mut q: u32) -> bool {
    let mut depth = 0;
    loop {
        let t = g.tok(q);
        match t.kind() {
            k::LP | k::LB | k::LC => {
                let before = g.tok(q - 1);
                if t.kind() == k::LP && matches!(before.kind(), k::IDENT | k::GT | k::RP)
                    || before == k::BANG && g.tok(q - 2).payload() != s::CFG
                {
                    return true;
                }
                depth += 1;
            }
            k::RP | k::RB | k::RC => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            }
            k::SEMI if depth == 0 => return false,
            k::EOF => return true,
            _ => {}
        }
        q += 1;
    }
}
