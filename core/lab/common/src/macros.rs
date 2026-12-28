//! `macro_rules!`: what a call matches, and the tokens it stands for.
//!
//! A lab calls `expand`, or `matches` alone if it wants to write or walk the result in its own way.

use crate::token::{Kind, Mark, Symbol, Symbols, Tok, closing};
use std::ops::Range;

pub struct Macro {
    pub name: Symbol,
    pub rules: Vec<Rule>,
    /// Some rule can write items. Items that a call gives within a block are in the tables already.
    pub may_give_items: bool,
}

pub struct Rule {
    pattern: Vec<Pat>,
    pub output: Vec<Out>,
    slots: Vec<Fragment>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fragment { Expr, Ident, Tt, Ty, Pat, Literal, Block, Lifetime }

enum Pat {
    Tok(Kind, Symbol),
    Group(Kind, Vec<Pat>),
    Var { slot: usize, fragment: Fragment },
    Repeat { body: Vec<Pat>, separator: Option<Tok>, op: Kind, slots: Vec<usize> },
}

pub enum Out {
    Tok(Tok),
    Var(usize),
    /// `slots`: those that it repeats over.
    Repeat { body: Vec<Out>, separator: Option<Tok>, slots: Vec<usize> },
}

/// What a `$name` got: tokens of the call, or one entry per repetition.
#[derive(Clone, Debug)]
pub enum Bound {
    Tokens(Fragment, Range<usize>),
    Many(Vec<Bound>),
}

pub struct Matched<'a> {
    pub rule: &'a Rule,
    /// By slot.
    pub bound: Vec<Bound>,
}

impl Macro {
    /// `args`: the tokens between the brackets of the call.
    pub fn matches(&self, args: &[Tok]) -> Option<Matched<'_>> {
        self.rules.iter().find_map(|rule| {
            let mut bound = vec![Bound::Many(Vec::new()); rule.slots.len()];
            let end = match_all(&rule.pattern, args, 0, &mut bound)?;
            (end == args.len()).then_some(Matched { rule, bound })
        })
    }

    /// Appends what the call stands for. Tokens from the rule get `mark`, those of the call keep theirs.
    /// `None`: no rule fits.
    pub fn expand(&self, args: &[Tok], mark: Mark, out: &mut Vec<Tok>) -> Option<()> {
        let matched = self.matches(args)?;
        let bound: Vec<&Bound> = matched.bound.iter().collect();
        write(&matched.rule.output, args, mark, &bound, out)
    }
}

fn write(body: &[Out], args: &[Tok], mark: Mark, bound: &[&Bound], out: &mut Vec<Tok>) -> Option<()> {
    for part in body {
        match part {
            Out::Tok(tok) => out.push(Tok { mark, ..*tok }),
            Out::Var(slot) => {
                let Bound::Tokens(fragment, range) = bound[*slot] else { return None };
                let toks = &args[range.clone()];
                if *fragment == Fragment::Expr && toks.len() > 1 {
                    let (first, last) = (toks[0], toks[toks.len() - 1]);
                    out.push(Tok { kind: Kind::OpenNone, ..first });
                    out.extend_from_slice(toks);
                    out.push(Tok { kind: Kind::CloseNone, ..last });
                } else {
                    out.extend_from_slice(toks);
                }
            }
            Out::Repeat { body, separator, slots } => {
                let count = |slot: &usize| match bound[*slot] {
                    Bound::Many(all) => Some(all.len()),
                    Bound::Tokens(..) => None,
                };
                let times = slots.iter().find_map(count)?;
                if slots.iter().filter_map(count).any(|n| n != times) { return None }
                for i in 0..times {
                    if let (Some(separator), true) = (separator, i > 0) {
                        out.push(Tok { mark, ..*separator });
                    }
                    let inner: Vec<&Bound> = bound.iter().enumerate().map(|(slot, bound)| match bound {
                        Bound::Many(all) if slots.contains(&slot) => &all[i],
                        _ => *bound,
                    }).collect();
                    write(body, args, mark, &inner, out)?;
                }
            }
        }
    }
    Some(())
}

fn match_all(pattern: &[Pat], args: &[Tok], mut at: usize, bound: &mut [Bound]) -> Option<usize> {
    for part in pattern {
        match part {
            Pat::Tok(kind, sym) => {
                let tok = args.get(at)?;
                if tok.kind != *kind || tok.sym != *sym { return None }
                at += 1;
            }
            Pat::Group(open, inside) => {
                if args.get(at)?.kind != *open { return None }
                let close = closing(args, at)?;
                if match_all(inside, &args[..close], at + 1, bound)? != close { return None }
                at = close + 1;
            }
            Pat::Var { slot, fragment } => {
                let end = fragment_end(*fragment, args, at).filter(|end| *end > at)?;
                bound[*slot] = Bound::Tokens(*fragment, at..end);
                at = end;
            }
            Pat::Repeat { body, separator, op, slots } => {
                let mut times = 0;
                let mut inner = bound.to_vec();
                loop {
                    let mut next = at;
                    if times > 0 {
                        if *op == Kind::Question { break }
                        if let Some(separator) = separator {
                            if args.get(at).is_none_or(|t| t.kind != separator.kind || t.sym != separator.sym) { break }
                            next += 1;
                        }
                    }
                    match match_all(body, args, next, &mut inner) {
                        Some(end) if end > at => at = end,
                        _ => break,
                    }
                    for &slot in slots {
                        if let Bound::Many(all) = &mut bound[slot] {
                            all.push(std::mem::replace(&mut inner[slot], Bound::Many(Vec::new())));
                        }
                    }
                    times += 1;
                }
                if times == 0 && *op == Kind::Plus { return None }
            }
        }
    }
    Some(at)
}

/// Where the fragment that starts at `at` ends. What may follow it is fixed by the language, so signs are enough.
fn fragment_end(fragment: Fragment, args: &[Tok], at: usize) -> Option<usize> {
    let first = args.get(at)?.kind;
    match fragment {
        Fragment::Ident => matches!(first, Kind::Ident | Kind::SelfValue | Kind::SelfType).then_some(at + 1),
        Fragment::Lifetime => (first == Kind::Lifetime).then_some(at + 1),
        Fragment::Literal if first == Kind::Minus => args.get(at + 1)?.kind.is_literal().then_some(at + 2),
        Fragment::Literal => first.is_literal().then_some(at + 1),
        Fragment::Block if first != Kind::OpenBrace => None,
        Fragment::Block | Fragment::Tt if first.is_open() => closing(args, at).map(|close| close + 1),
        Fragment::Block | Fragment::Tt => Some(at + 1),
        Fragment::Expr => until(args, at, &[Kind::Comma, Kind::Semi, Kind::FatArrow], true),
        Fragment::Ty => until(args, at, &[Kind::Comma, Kind::Semi, Kind::FatArrow, Kind::Eq, Kind::Colon, Kind::Or, Kind::OpenBrace, Kind::As, Kind::Where], false),
        Fragment::Pat => until(args, at, &[Kind::Comma, Kind::FatArrow, Kind::Eq, Kind::If, Kind::In], true),
    }
}

/// The next of `stop` that is not within brackets, `::<..>` or the parameters of a closure.
fn until(args: &[Tok], mut at: usize, stop: &[Kind], expr: bool) -> Option<usize> {
    let mut operand = true; // an operand is expected, so `|` starts a closure
    let mut angle = 0i32;
    while let Some(tok) = args.get(at) {
        let kind = tok.kind;
        if angle == 0 && stop.contains(&kind) { break }
        if kind.is_open() {
            at = closing(args, at)?;
            operand = false;
        } else if kind.is_close() {
            break;
        } else if angle > 0 || (kind == Kind::Lt && (!expr || at > 0 && args[at - 1].kind == Kind::PathSep || operand)) {
            angle += match kind { Kind::Lt => 1, Kind::Gt => -1, Kind::Shr => -2, _ => 0 };
            if angle < 0 { break }
            operand = false;
        } else if !expr && matches!(kind, Kind::Gt | Kind::Shr) {
            break;
        } else if expr && operand && kind == Kind::Or {
            at += 1;
            while args.get(at)?.kind != Kind::Or {
                at = if args[at].kind.is_open() { closing(args, at)? + 1 } else { at + 1 };
            }
        } else {
            operand = !(kind.is_literal() || matches!(kind, Kind::Ident | Kind::SelfValue | Kind::SelfType | Kind::Question));
        }
        at += 1;
    }
    Some(at)
}

/// Reads the rules between the brackets of `macro_rules! name { .. }`.
pub(crate) fn read_macro(name: Symbol, toks: &[Tok], symbols: &Symbols) -> Result<Macro, String> {
    let mut rules = Vec::new();
    let mut at = 0;
    while at < toks.len() {
        let group = |at: usize| {
            let open = toks.get(at).filter(|t| t.kind.is_open()).ok_or("a rule has brackets")?;
            let close = closing(toks, at).ok_or("a bracket is open")?;
            Ok::<_, String>((open.kind, at + 1..close))
        };
        let (_, left) = group(at)?;
        if toks.get(left.end + 1).is_none_or(|t| t.kind != Kind::FatArrow) { return Err("`=>` is missing".into()) }
        let (_, right) = group(left.end + 2)?;
        at = right.end + 1;
        if toks.get(at).is_some_and(|t| t.kind == Kind::Semi) { at += 1 }
        let mut slots = Vec::new();
        let pattern = read_pattern(&toks[left], symbols, &mut slots)?;
        let output = read_output(&toks[right], &slots)?;
        rules.push(Rule { pattern, output, slots: slots.into_iter().map(|(_, fragment)| fragment).collect() });
    }
    let may_give_items = rules.iter().any(|rule| gives_items(&rule.output));
    Ok(Macro { name, rules, may_give_items })
}

fn gives_items(output: &[Out]) -> bool {
    let mut depth = 0;
    let mut start = true;
    for part in output {
        match part {
            Out::Tok(tok) => {
                if depth == 0 && start && starts_item(tok.kind) { return true }
                depth += i32::from(tok.kind.is_open()) - i32::from(tok.kind.is_close());
                start = matches!(tok.kind, Kind::Semi | Kind::CloseBrace | Kind::CloseBracket);
            }
            Out::Var(_) => start = false,
            Out::Repeat { body, .. } => {
                if depth == 0 && gives_items(body) { return true }
                start = true;
            }
        }
    }
    false
}

/// At the start of a statement, this word begins an item. (`const {` and `unsafe {` are not in the subset.)
pub fn starts_item(kind: Kind) -> bool {
    matches!(kind, Kind::Fn | Kind::Struct | Kind::Enum | Kind::Trait | Kind::Impl | Kind::Const | Kind::Use | Kind::Mod | Kind::Pub | Kind::Type)
}

/// What stands behind `$( .. )`: separator, sign, and the index behind them.
fn repetition(toks: &[Tok], mut at: usize) -> Result<(Option<Tok>, Kind, usize), String> {
    let op = |at: usize| toks.get(at).map(|t| t.kind).filter(|k| matches!(k, Kind::Star | Kind::Plus | Kind::Question));
    let mut separator = None;
    if op(at).is_none() || (op(at + 1).is_some() && op(at) != Some(Kind::Star)) {
        separator = toks.get(at).copied();
        at += 1;
    }
    Ok((separator, op(at).ok_or("`$(..)` needs `*`, `+` or `?`")?, at + 1))
}

fn read_pattern(toks: &[Tok], symbols: &Symbols, slots: &mut Vec<(Symbol, Fragment)>) -> Result<Vec<Pat>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < toks.len() {
        let tok = toks[at];
        let next = toks.get(at + 1).map(|t| t.kind);
        if tok.kind == Kind::Dollar && next == Some(Kind::OpenParen) {
            let close = closing(toks, at + 1).ok_or("a bracket is open")?;
            let from = slots.len();
            let body = read_pattern(&toks[at + 2..close], symbols, slots)?;
            let (separator, op, end) = repetition(toks, close + 1)?;
            out.push(Pat::Repeat { body, separator, op, slots: (from..slots.len()).collect() });
            at = end;
        } else if tok.kind == Kind::Dollar {
            let kind = toks.get(at + 3).ok_or("`$name:kind` is cut short")?;
            let fragment = match symbols.text(kind.sym) {
                "expr" => Fragment::Expr,
                "ident" => Fragment::Ident,
                "tt" => Fragment::Tt,
                "ty" | "path" => Fragment::Ty,
                "pat" => Fragment::Pat,
                "literal" => Fragment::Literal,
                "block" => Fragment::Block,
                "lifetime" => Fragment::Lifetime,
                other => return Err(format!("`${other}` is left out")),
            };
            out.push(Pat::Var { slot: slots.len(), fragment });
            slots.push((toks[at + 1].sym, fragment));
            at += 4;
        } else if tok.kind.is_open() {
            let close = closing(toks, at).ok_or("a bracket is open")?;
            out.push(Pat::Group(tok.kind, read_pattern(&toks[at + 1..close], symbols, slots)?));
            at = close + 1;
        } else {
            out.push(Pat::Tok(tok.kind, tok.sym));
            at += 1;
        }
    }
    Ok(out)
}

fn read_output(toks: &[Tok], slots: &[(Symbol, Fragment)]) -> Result<Vec<Out>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < toks.len() {
        let tok = toks[at];
        let next = toks.get(at + 1);
        if tok.kind == Kind::Dollar && next.is_some_and(|t| t.kind == Kind::OpenParen) {
            let close = closing(toks, at + 1).ok_or("a bracket is open")?;
            let body = read_output(&toks[at + 2..close], slots)?;
            let (separator, _, end) = repetition(toks, close + 1)?;
            let mut used = Vec::new();
            slots_in(&body, &mut used);
            out.push(Out::Repeat { body, separator, slots: used });
            at = end;
        } else if tok.kind == Kind::Dollar {
            let name = next.ok_or("`$` at the end")?.sym;
            let slot = slots.iter().position(|(slot, _)| *slot == name).ok_or("`$name` that no pattern has")?;
            out.push(Out::Var(slot));
            at += 2;
        } else {
            out.push(Out::Tok(tok));
            at += 1;
        }
    }
    Ok(out)
}

fn slots_in(body: &[Out], used: &mut Vec<usize>) {
    for part in body {
        match part {
            Out::Tok(_) => {}
            Out::Var(slot) => used.push(*slot),
            Out::Repeat { slots, .. } => used.extend(slots),
        }
    }
}
