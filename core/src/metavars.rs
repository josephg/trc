//! The lint `meta_variable_misuse`: whether the `$x` in the rules of a `macro_rules!` repeat as they do in its
//! patterns, also in the macros that it defines.
use crate::{
    collect,
    glob::*,
    lex::{k, kw, odd, s, tok},
    lint::{close, regions},
};
use std::collections::HashMap;

/// The operators of the repetitions around a place, from the outermost in: the tokens `*`, `+` or `?`.
type Ops = Vec<u32>;
/// For each variable of a macro the repetitions in which its pattern has it.
type Binders = HashMap<u32, Ops>;
/// What is known where a macro is defined within the rule of another one.
struct Outer {
    binders: Binders,
    ops: Ops,
}

/// What stands at a token, with the end of it.
enum Tree {
    Var(u32),
    Repeat { from: u32, to: u32, op: u32 },
    Group(u32, u32),
    Other,
}

struct Check<'a> {
    g: &'a G,
    found: Vec<(u32, String)>,
    outer: Vec<Outer>,
}

/// The places and messages, for all macros of this crate.
pub fn read(g: &G) -> Vec<(u32, String)> {
    let mut check = Check { g, found: vec![], outer: vec![] };
    for (a, b) in regions(g, false) {
        let mut q = a;
        while q < b {
            let t = g.tok(q);
            if t & 63 == k::GAP {
                q += t >> 6;
                continue;
            }
            q += 1;
            if t != tok(k::MACID, s::MACRO_RULES) || g.tok(q) != k::BANG {
                continue;
            }
            let body = collect::call_group(g, q - 1);
            if !matches!(g.tok(body) & 63, k::LP | k::LB | k::LC) {
                continue;
            }
            let end = close(g, body);
            check.rules(body + 1, end);
            q = end + 1;
        }
    }
    check.found
}

impl Check<'_> {
    fn t(&self, q: u32) -> u32 {
        self.g.tok(q)
    }
    fn is_group(&self, q: u32) -> bool {
        matches!(self.t(q) & 63, k::LP | k::LB | k::LC)
    }
    /// What begins at `q`, and where the next one does.
    fn tree(&self, q: u32) -> (Tree, u32) {
        if self.is_group(q) {
            let e = close(self.g, q);
            return (Tree::Group(q + 1, e), e + 1);
        }
        if self.t(q) != odd::DOLLAR {
            return (Tree::Other, q + 1);
        }
        let n = self.t(q + 1);
        match n & 63 {
            k::LP => {
                let (from, to) = (q + 2, close(self.g, q + 1));
                let is_op = |t: u32| matches!(t, k::STAR | k::PLUS | odd::QUEST);
                // A separator may be before the operator.
                let at = if is_op(self.t(to + 1)) { to + 1 } else { to + 2 };
                (Tree::Repeat { from, to, op: self.t(at) }, at + 1)
            }
            // `${count(x)}`
            k::LC => (Tree::Other, close(self.g, q + 1) + 1),
            k::KW if n == kw(s::CRATE) => (Tree::Other, q + 2),
            k::IDENT | k::MACID | k::KW => (Tree::Var(n >> 6), q + 2),
            _ => (Tree::Other, q + 1),
        }
    }
    /// The rules in `q..end`, `(..) => {..};`. Returns where they end.
    fn rules(&mut self, mut q: u32, end: u32) -> u32 {
        while q < end && self.is_group(q) {
            let pattern_end = close(self.g, q);
            if self.t(pattern_end + 1) != k::FATARROW || !self.is_group(pattern_end + 2) {
                break;
            }
            let mut binders = Binders::new();
            self.pattern(q + 1, pattern_end, &mut binders, &vec![]);
            let body = pattern_end + 2;
            let body_end = close(self.g, body);
            self.body(body + 1, body_end, &binders, &vec![]);
            q = body_end + 1;
            if self.t(q) != k::SEMI {
                break;
            }
            q += 1;
        }
        q
    }
    /// The pattern in `q..end` declares variables. In a macro within another one a name may be a variable of that.
    fn pattern(&mut self, mut q: u32, end: u32, binders: &mut Binders, ops: &Ops) {
        while q < end {
            let (tree, next) = self.tree(q);
            match tree {
                Tree::Var(name) if binders.contains_key(&name) => {
                    // At the top it is an error in any case.
                    if !self.outer.is_empty() {
                        self.found.push((q, "duplicate matcher binding".into()));
                    }
                }
                Tree::Var(name) if self.outer.iter().any(|o| o.binders.contains_key(&name)) => {
                    self.occurs(q, name, binders, ops)
                }
                Tree::Var(name) => {
                    binders.insert(name, ops.clone());
                }
                Tree::Repeat { from, to, op } => {
                    let inner = [ops.as_slice(), &[op]].concat();
                    self.pattern(from, to, binders, &inner);
                }
                Tree::Group(from, to) => self.pattern(from, to, binders, ops),
                Tree::Other => {}
            }
            q = next;
        }
    }
    /// The variables in what a rule makes, `q..end`.
    fn body(&mut self, mut q: u32, end: u32, binders: &Binders, ops: &Ops) {
        while q < end {
            if self.t(q) & 63 == k::MACID && self.t(q) >> 6 == s::MACRO_RULES && self.t(q + 1) == k::BANG {
                let named = self.t(q + 2) == odd::DOLLAR;
                let rules = q + 3 + named as u32;
                if named {
                    self.body(q + 2, rules, binders, ops);
                }
                if self.t(rules) & 63 == k::LC {
                    let e = close(self.g, rules);
                    self.outer.push(Outer { binders: binders.clone(), ops: ops.clone() });
                    let rest = self.rules(rules + 1, e);
                    self.outer.pop();
                    self.body(rest, e, binders, ops);
                    q = e + 1;
                    continue;
                }
                q = rules;
                continue;
            }
            let (tree, next) = self.tree(q);
            match tree {
                Tree::Var(name) => self.occurs(q, name, binders, ops),
                Tree::Repeat { from, to, op } => {
                    let inner = [ops.as_slice(), &[op]].concat();
                    self.body(from, to, binders, &inner);
                }
                Tree::Group(from, to) => self.body(from, to, binders, ops),
                Tree::Other => {}
            }
            q = next;
        }
    }
    /// Variable `name` is used at `q`, within the repetitions `ops`: do they begin with those of its declaration?
    fn occurs(&mut self, q: u32, name: u32, binders: &Binders, ops: &Ops) {
        let mut around = ops.clone();
        let mut declared = binders.get(&name);
        for outer in self.outer.iter().rev() {
            if declared.is_some() {
                break;
            }
            around = [outer.ops.as_slice(), &around].concat();
            declared = outer.binders.get(&name);
        }
        let name = self.g.name(name);
        let message = match declared {
            None => format!("unknown macro variable `{name}`"),
            Some(d) if around.starts_with(d) => return,
            Some(d) if d.starts_with(&around) => format!("variable `{name}` is still repeating at this depth"),
            Some(_) => "meta-variable repeats with different Kleene operator".into(),
        };
        self.found.push((q, message));
    }
}
