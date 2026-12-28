//! The other errors of a body. Reading one stops at its first error, which costs a correct program nothing. Once an
//! error is certain, the body is read again and again, each time without the parts that were wrong: in their place is
//! a value that fits everywhere. rustc goes on after an error too, and tells of nothing that follows from an earlier
//! one: what mentions a variable whose type nobody knows now is left out here as well.
use crate::attr::open_of;
use crate::fx::Fx;
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, odd, s};
use crate::mac::opens;
use crate::marks::Extent;
use crate::spans::head_words;

/// So many tokens of one body are read again at most: half a second. rustc knows no such limit; nobody reads as many
/// errors as that needs.
const MOST: usize = 30_000_000;

/// A part of a body that can be left out alone.
#[derive(Clone, Copy, PartialEq)]
struct Part {
    from: u32,
    to: u32,
    kind: Kind,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Expression,
    /// With its `;`.
    Statement,
    /// All alternatives of it.
    Pattern,
    /// One that a tuple or array on the left of a `=` gives a value.
    Place,
}

/// The variable that token `word` names has no type between `from` and `to`.
struct Open {
    word: u32,
    from: u32,
    to: u32,
}

/// What stands for the parts that are left out so far.
struct Left<'g> {
    g: &'g G,
    /// The `{` of the body.
    body: u32,
    parts: Vec<Part>,
    /// Are the tokens of the program not in place now?
    out: bool,
    /// Of parts whose type is known all the same: the part, the token that stands for it, and the type.
    typed: Vec<(Part, u32, Ty)>,
    /// The tokens there now or before, whichever are not in the program.
    tokens: Vec<(u32, u32)>,
    /// Names of variables without a type, and where they are these: from the pattern to the end of the block.
    open: Vec<Open>,
    /// From where to where a `match` reaches of which an arm has another type than the others: it has none then.
    untyped: Vec<(u32, u32)>,
    /// Has it been said that a type is not known? What holds such a type is quiet then.
    unknown_told: bool,
}

/// All errors of fn `f`, in which `first` was found, in the order of the text.
#[cold]
pub fn all_errors(g: &G, f: FnId, first: CompileError) -> Vec<CompileError> {
    let body = g.fns[f].body();
    let mut found: Vec<CompileError> = vec![];
    if body == 0 || body >= crate::X0 || g.tok(body).kind() != k::LC {
        return vec![first];
    }
    let mut left = Left {
        g,
        body,
        out: false,
        parts: vec![],
        typed: vec![],
        tokens: vec![],
        open: vec![],
        untyped: vec![],
        unknown_told: false,
    };
    let broken = g
        .broken_in(body)
        .map(|x| Part { from: x.from, to: x.to, kind: Kind::Expression });
    let broken: Vec<Part> = broken.collect();
    // Of a body with an error of syntax rustc tells neither that a type is open nor anything of loans.
    let is_doubtful = |e: &CompileError| !broken.is_empty() && (is_open_type(e) || stage(e) == 3);
    if is_doubtful(&first) {
        return vec![];
    }
    left.parts.extend(&broken);
    // The value of such a block has no type, nor has a closure whose body it is.
    for part in &broken {
        let mut around = vec![];
        in_block(g, body, crate::around::opener(g, part.from), &mut around);
        let of_values = around.into_iter().filter(|part| part.kind == Kind::Expression);
        left.open.extend(of_values.flat_map(|part| names_without_type(g, part)));
    }
    let syntax = crate::mac::syntax::is_of_text(g, &first);
    let rounds = if syntax {
        0
    } else {
        1 + MOST / g.tok(body).payload() as usize
    };
    for round in 0..rounds {
        let mut fx = Fx::new(g);
        fx.telling = true;
        fx.given_types = left.typed.iter().map(|x| (x.1, x.2)).collect();
        // The borrow checker has nothing to say beside other errors.
        let read = guard(|| crate::typenames::telling(|| if round == 0 { fx.func(f) } else { fx.read_body(f) }));
        left.put_back();
        let Err(mut e) = read else { break };
        if e.is_internal() {
            crate::internal::remember(e.msg);
            break;
        }
        if e.tok == 0 {
            e.tok = fx.lost(f);
        }
        let annotated = if e.msg == "type annotations needed" {
            guard(|| fx.annotate(e.clone()))
                .ok()
                .map(|e| guard(|| fx.with_open_trait(e.clone())).unwrap_or(e))
        } else {
            None
        };
        g.blame(&mut e);
        if round == 0 {
            if (e.tok, e.code()) != (first.tok, first.code()) && e.msg != first.msg {
                let what = format!("{}:{}: the second reading of a body, first `{}`", file!(), line!(), first.msg);
                crate::fail::tell_dropped(&what, &e);
                break;
            }
        }
        if let Some(better) = annotated {
            e = better;
            g.blame(&mut e);
        }
        // What stands for a part begins elsewhere than that.
        let again = left.typed.iter().position(|x| (x.0.from..x.0.to).contains(&e.tok));
        if let Some(i) = again {
            e.tok = left.typed[i].0.from;
            e.spot = e.tok;
        }
        e = guard(|| crate::fx::operands::at_operand(g, e.clone(), fx.p)).unwrap_or(e);
        if stage(&e) == 3 {
            // What is assigned to is looked at before the end, and there may be more errors behind it.
            let of_places = ["E0384", "E0594", "E0596"].iter().any(|code| e.has_code(code));
            let is_early = of_places && fx.p < body + g.tok(body).payload();
            // Without all the parts what is said at the end may not be true.
            let by_type = e.msg.contains(" data in dereference of ")
                || e.msg.contains(" data in an index of ")
                || e.msg.contains(" data in an `");
            if is_early || by_type || round == 0 {
                found.push(e.clone());
                found.extend(fx.others.drain(..).map(|mut e| {
                    g.blame(&mut e);
                    e
                }));
            }
            let Some(part) = left.next(body, e.tok).filter(|_| is_early || by_type) else {
                break;
            };
            left.leave_out(part, None);
            left.swap();
            continue;
        }
        if let Some(value) = value_of_closure(g, &e) {
            e.tok = value;
            e.spot = value;
        }
        // Without that `..` the elements would be too few.
        let second_rest = e.msg.starts_with("`..` can only be used once per");
        let of_part = if second_rest { group_around(g, e.tok) } else { e.tok };
        let part = left.next(body, of_part);
        if e.has_code("E0308") {
            let matched = || Some(fx.tn(fx.taken_apart()?));
            if let Some((value, extent, label)) = beside_pattern(g, body, e.tok, matched) {
                e = e.beside(value, extent, label);
                // Nothing else tells what it had to be.
                let more = e.more.as_mut().unwrap();
                more.wanted = None;
                more.extent = guard(|| g.skip_pat(e.tok)).ok().map(Extent::UpTo);
            }
        }
        let (at, mismatch, unknown) = (e.tok, e.has_code("E0308"), e.has_code("E0282"));
        if e.has_code("E0277") {
            e = guard(|| crate::typenames::telling(|| fx.with_origins(e.clone()))).unwrap_or(e);
        }
        // A bound may be asked for by the name of a struct and again by its fields.
        let same = |x: &CompileError| {
            let lacking = |e: &CompileError| Some(e.more.as_ref()?.unmet.as_ref()?.name.clone());
            // `let a: T`
            let is_of_type =
                |e: &CompileError| g.tok(e.tok - 1) == k::COLON && [kw(s::LET), kw(s::MUT)].contains(&g.tok(e.tok - 3));
            let is_around = || part.is_some_and(|part| (part.from..part.to).contains(&x.tok));
            // What the types of variables ask for is looked at once.
            x.msg == e.msg
                && x.has_code("E0277")
                && (is_around() || is_of_type(x) && is_of_type(&e) && lacking(x) == lacking(&e))
        };
        let others: Vec<CompileError> = fx
            .others
            .drain(..)
            .map(|mut e| {
                g.blame(&mut e);
                e
            })
            .collect();
        // The value of `a + b` has the type of `a`, whatever `b` is.
        let operand = fx
            .right_operand
            .filter(|x| x.at == e.tok && part.is_some_and(|part| part.from == e.tok));
        let operand = operand
            .and_then(|x| guard(|| fx.norm(x.wanted, true)).ok())
            .filter(|ty| !ty.is_local());
        let result = known_result(&mut fx, &e, part).or(operand);
        if !left.follows(&e, part) && !found.iter().any(same) {
            found.push(e);
        }
        found.extend(others.into_iter().filter(|e| !left.follows(e, part)));
        left.unknown_told |= unknown;
        // The known type of that does not fit where it stands, so now it fits everywhere.
        if let Some(i) = again {
            let (part, ..) = left.typed.swap_remove(i);
            left.open.extend(names_without_type(g, part));
            left.swap();
            continue;
        }
        let Some(part) = part else { break };
        if mismatch && at == part.from {
            left.no_type(match_of_arm(g, part.from));
        }
        left.leave_out(part, result);
        left.swap();
        if round + 1 == rounds {
            eprintln!("note: errors behind the {}th of this body are not looked for\n", found.len());
        }
    }
    left.put_back();
    if found.is_empty() {
        return if broken.is_empty() { vec![first] } else { vec![] };
    }
    found.retain(|e| !is_doubtful(e));
    if found.iter().all(|e| stage(e) == 3) {
        one_of_each_value(g, &mut found);
    }
    one_of_each_call(g, &mut found);
    one_of_each_block(g, &mut found);
    no_field_beside_missing(g, &mut found);
    no_operand_of_wrong_operator(g, &mut found);
    // An open type may follow from any other error, and rustc tells of one in a body.
    let open = is_open_type;
    let of_places = found.first().is_some_and(|e| stage(e) == 3);
    if found.iter().all(open) {
        found.truncate(1);
    } else if of_places && found.iter().all(|e| open(e) || stage(e) == 3) {
        // What was left out may have told that type.
        found.retain(|e| !open(e));
    } else if found.iter().any(|e| !open(e) && stage(e) < 3) {
        found.retain(|e| !open(e));
    }
    // What a later pass finds is not told where an earlier one has failed.
    let first = found.iter().map(stage).min().unwrap_or(0);
    found.retain(|e| stage(e) == first);
    // A search without an end may be one for the type of what is wrong.
    let endless = |e: &CompileError| e.has_code("E0275");
    if !found.iter().all(endless) {
        found.retain(|e| !endless(e));
    }
    // One with an error in it is no coroutine yet, and what a closure holds is not known either.
    let of_contents = |e: &CompileError| {
        let of_closure = e.msg.contains("{closure@") && (e.msg.contains("}: Copy`") || e.msg.contains("}: Clone`"));
        e.has_code("E0277") && (e.msg.contains("`{coroutine") && e.msg.contains("}: ") || of_closure)
    };
    if !found.iter().all(of_contents) {
        found.retain(|e| !of_contents(e));
    }
    found
}

/// Of a place that several rules forbid, and of a variable without a value, rustc tells once.
fn one_of_each_value(g: &G, found: &mut Vec<CompileError>) {
    found.sort_by_key(|e| g.order(e.tok));
    // What a guard moves is told as such, and no use of it later.
    let guarded: Vec<String> = found
        .iter()
        .filter(|e| e.msg.ends_with("in pattern guard"))
        .filter_map(|e| words(&e.msg).first().map(|name| name.to_string()))
        .collect();
    let mut of_match: Option<(u32, String)> = None;
    found.retain(|e| {
        // All moves out of the value of a `match` are one error, at that value.
        if of_match.as_ref().is_some_and(|(end, msg)| e.tok < *end && e.msg == *msg) {
            return false;
        }
        if e.tok != 0 && g.tok(e.tok - 1) == kw(s::MATCH) {
            let body = flat(g, e.tok, u32::MAX).find(|q| g.tok(*q).kind() == k::LC).unwrap_or(e.tok);
            of_match = Some((body + g.tok(body).payload(), e.msg.clone()));
        }
        true
    });
    let mut before: Vec<Used> = vec![];
    found.retain(|e| {
        if stage(e) != 3 {
            return true;
        }
        let this = Used::new(g, e);
        let new = !guarded.contains(&this.name) && !before.iter().any(|x| x.covers(&this));
        if this.moves {
            before.retain(|x| x.name != this.name || x.end <= e.tok);
        }
        before.push(this);
        new
    });
}

/// The use of a place that an error of the borrow checker is about.
struct Used {
    code: String,
    tok: u32,
    /// Where the block around ends.
    end: u32,
    name: String,
    /// It is the message about a part of the value that is gone.
    part: bool,
    /// The variable is moved once more here: the next use in the block is that of another move.
    moves: bool,
}

impl Used {
    fn new(g: &G, e: &CompileError) -> Used {
        let code = e.code().unwrap_or_default();
        let named = matches!(&code[..], "E0381" | "E0382" | "E0597");
        let name = e.msg.split('`').nth(1).filter(|_| named).unwrap_or_default();
        let part = name.contains('.');
        let variable = name.split(['.', '[']).next().unwrap_or_default().trim_start_matches('*');
        Used {
            code,
            tok: e.tok,
            end: block_end(g, e.tok),
            name: variable.to_string(),
            part,
            moves: e.msg.starts_with("use of moved value"),
        }
    }
    /// Is this told, and `next`, which stands behind it in the text, not?
    fn covers(&self, next: &Used) -> bool {
        if self.tok == next.tok && self.name.is_empty() == next.name.is_empty() {
            return true;
        }
        if self.name.is_empty() || self.name != next.name || self.code != next.code {
            return false;
        }
        match &next.code[..] {
            // Two variables may have the same name.
            "E0597" => next.tok < self.end,
            // In a pattern: the part that it moves, and at the name again the whole.
            "E0382" if self.part && !next.part => next.tok - self.tok < 6,
            "E0382" => self.part == next.part && !(self.moves && next.tok < self.end),
            _ => true,
        }
    }
}

/// Several arguments of one call that have wrong types are one error, which is told of what is called. If their number
/// is wrong, that is the error.
fn one_of_each_call(g: &G, found: &mut Vec<CompileError>) {
    let call = |e: &CompileError| {
        let argument = e.msg == "mismatched types" && e.at.is_none() && e.tok < crate::X0;
        argument.then(|| call_of(g, e.tok)).flatten()
    };
    let counts: Vec<u32> = found
        .iter()
        .filter(|e| e.has_code("E0057") || e.has_code("E0061"))
        .map(|e| e.tok)
        .collect();
    let miscounted = |open: u32| counts.iter().any(|tok| (callee(g, open).0..=open).contains(tok));
    found.retain(|e| !call(e).is_some_and(miscounted));
    let calls: Vec<u32> = found.iter().filter_map(call).collect();
    let label = |e: &CompileError| e.more.as_ref().map_or(String::new(), |more| more.label.clone());
    let labels: Vec<(u32, u32, String)> = found.iter().filter_map(|e| Some((call(e)?, e.tok, label(e)))).collect();
    let mut told: Vec<u32> = vec![];
    let of_calls = std::mem::take(found).into_iter().filter_map(|e| {
        let Some(open) = call(&e).filter(|open| calls.iter().filter(|x| *x == open).count() > 1) else {
            return Some(e);
        };
        let first = !told.contains(&open);
        told.push(open);
        let (at, what) = callee(g, open);
        first.then(|| {
            let e = CompileError {
                placed: true,
                ..CompileError::new(at, format!("arguments to this {what} are incorrect"))
            }
            .with_code(308);
            let of_call: Vec<(u32, String)> =
                labels.iter().filter(|x| x.0 == open).map(|x| (x.1, x.2.clone())).collect();
            guard(|| crate::fx::arguments::unlike(g, e.clone(), open, &of_call)).unwrap_or(e)
        })
    });
    *found = of_calls.collect();
}

/// All `break` that would leave a block, if it had a label, are one error.
fn one_of_each_block(g: &G, found: &mut Vec<CompileError>) {
    let mut told: Vec<u32> = vec![];
    found.retain(|e| {
        let left = e.has_code("E0268").then(|| block_with_a_value(g, e.tok)).flatten();
        left.is_none_or(|open| {
            let first = !told.contains(&open);
            told.push(open);
            first
        })
    });
}

/// The `{` of the block around `q` that is an expression of its own, if there is one in the same fn or closure.
fn block_with_a_value(g: &G, q: u32) -> Option<u32> {
    let mut p = q - 1;
    loop {
        p = match g.tok(p).kind() {
            k::RP | k::RB | k::RC | k::NTC => open_of(g, p) - 1,
            k::LC if matches!(g.tok(p - 1), k::EQ | k::SEMI) => return Some(p),
            k::LC if g.tok(p - 1).kind() == k::RP || g.tok(p - 1) == k::OR => return None,
            k::EOF => return None,
            _ => p - 1,
        };
    }
}

/// A struct that lacks fields and has `..rest` in the value of another one has lost its comma: that is the error.
fn no_field_beside_missing(g: &G, found: &mut Vec<CompileError>) {
    let lacking: Vec<u32> = found.iter().filter(|e| e.has_code("E0063")).map(|e| e.tok).collect();
    let lacks = |field: u32| {
        let mut open = field - 1;
        while g.tok(open).kind() != k::LC {
            open = match g.tok(open).kind() {
                k::RP | k::RB | k::RC | k::NTC => open_of(g, open) - 1,
                k::SEMI | k::EOF => return None,
                _ => open - 1,
            };
        }
        let spread = flat(g, field, part_end(g, field, open + g.tok(open).payload())).any(|q| g.tok(q) == k::DOT2);
        (spread && lacking.contains(&crate::spans::primary_start(g, open))).then_some(())
    };
    found.retain(|e| {
        !e.has_code("E0308") || g.tok(e.tok - 1) != k::COLON && g.tok(e.tok) != k::DOT2 || lacks(e.tok).is_none()
    });
}

/// What is compared with a value that nothing can be compared with was read in the hope for its type.
fn no_operand_of_wrong_operator(g: &G, found: &mut Vec<CompileError>) {
    let wrong: Vec<u32> = found
        .iter()
        .map(|e| e.tok)
        .filter(|q| matches!(g.tok(*q), k::EQEQ | k::NE))
        .collect();
    found.retain(|e| {
        let before = e.tok - 1 - (g.tok(e.tok - 1).kind() == k::LB) as u32;
        // Of two numbers that are written there rustc tells both.
        let label = e.more.as_ref().map_or("", |more| &more.label);
        let of_literal = label.starts_with("expected integer") || label.starts_with("expected floating-point number");
        !(wrong.contains(&before) && (e.has_code("E0277") || e.has_code("E0308")) && !of_literal)
    });
}

/// The `(` of the call that has an argument that begins at `q`.
fn call_of(g: &G, q: u32) -> Option<u32> {
    if !matches!(g.tok(q - 1), k::COMMA) && g.tok(q - 1).kind() != k::LP {
        return None;
    }
    let mut p = q - 1;
    while g.tok(p).kind() != k::LP {
        p = match g.tok(p).kind() {
            k::RP | k::RB | k::RC | k::NTC => open_of(g, p) - 1,
            k::LB | k::LC | k::SEMI | k::EOF => return None,
            _ => p - 1,
        };
    }
    (crate::spans::ends_operand(g.tok(p - 1)) || matches!(g.tok(p - 1), k::GT | k::SHR)).then_some(p)
}

/// Where what is called by the `(` at `open` is named, and what it is.
fn callee(g: &G, open: u32) -> (u32, &'static str) {
    let start = crate::spans::primary_start(g, open);
    let last = open - 1;
    let generic = matches!(g.tok(last), k::GT | k::SHR);
    let name = if generic {
        crate::spans::open_angle(g, last) - 2
    } else {
        last
    };
    if g.tok(name - 1) == k::DOT {
        return (name, "method");
    }
    let is_type = |q: u32| g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()).starts_with(char::is_uppercase);
    let what = if g.tok(name).kind() == k::IDENT && !is_type(name) {
        "function"
    } else if name > start + 1 && is_type(name - 2) || ["Some", "Ok", "Err"].contains(&g.name(g.tok(name).payload())) {
        "enum variant"
    } else {
        "struct"
    };
    (start, what)
}

/// Is what the arguments that end at `close` are for called as a method?
pub fn is_method(g: &G, close: u32) -> bool {
    g.tok(close).kind() == k::RP && callee(g, open_of(g, close)).1 == "method"
}

/// Where the block around `q` ends.
/// Where the group opens that `q` is directly in.
fn group_around(g: &G, mut q: u32) -> u32 {
    let inner = q;
    while q > 0 && !matches!(g.tok(q).kind(), k::EOF) {
        q -= 1;
        if opens(g.tok(q)) && q + g.tok(q).payload() >= inner {
            return q;
        }
    }
    inner
}
fn block_end(g: &G, q: u32) -> u32 {
    let mut p = q;
    while !matches!(g.tok(p).kind(), k::RC | k::EOF) {
        p += if opens(g.tok(p)) { g.tok(p).payload() } else { 0 } + 1;
    }
    p
}

fn is_open_type(e: &CompileError) -> bool {
    e.msg.starts_with("type annotations needed") || e.has_code("E0790")
}

/// Which pass of rustc finds the error: 1 for types, 2 for patterns and what else needs all types, 3 for borrows and
/// what is dropped in constants.
fn stage(e: &CompileError) -> u8 {
    const PATTERNS: [&str; 7] = ["E0004", "E0005", "E0030", "E0133", "E0511", "E0512", "E0579"];
    const NOT_STRUCTURAL: &str = "constant of non-structural type";
    const BORROWS: [&str; 21] = [
        "E0373", "E0381", "E0382", "E0384", "E0493", "E0499", "E0501", "E0502", "E0503", "E0505", "E0506", "E0507",
        "E0508", "E0509", "E0515", "E0521", "E0594", "E0596", "E0597", "E0713", "E0716",
    ];
    match e.code() {
        Some(code) if PATTERNS.contains(&&code[..]) => 2,
        Some(code) if BORROWS.contains(&&code[..]) => 3,
        None if e.msg.starts_with(NOT_STRUCTURAL) => 2,
        None if e.msg.starts_with("lifetime may not live") || e.msg.starts_with("the borrow checker") => 3,
        _ => 1,
    }
}

impl Left<'_> {
    /// Puts the tokens of the program in place.
    fn put_back(&mut self) {
        if std::mem::take(&mut self.out) {
            self.swap();
            self.out = false;
        }
    }
    /// Exchanges the tokens of the program and those that stand for what is left out. Only this thread runs by now.
    fn swap(&mut self) {
        self.out = true;
        for (at, token) in &mut self.tokens {
            let there = self.g.toks.get(*at as usize);
            self.g.toks.set(*at as usize, *token);
            *token = there;
        }
    }
    /// The smallest part around the error at `q` that is not left out yet, in the body whose `{` is at `body`.
    fn next(&self, body: u32, q: u32) -> Option<Part> {
        let mut parts = vec![];
        if q > body && q < body + self.g.tok(body).payload() {
            in_block(self.g, body, q, &mut parts);
        }
        let gone = |part: &Part| self.parts.iter().any(|x| x.from <= part.from && part.to <= x.to);
        parts.into_iter().rev().find(|part| !gone(part))
    }
    /// The `match` at `around` has no type, nor has what a `let` gives its value.
    fn no_type(&mut self, around: Option<(u32, u32)>) {
        let Some((from, to)) = around else { return };
        self.untyped.push((from, to));
        self.open
            .extend(names_without_type(self.g, Part { from, to, kind: Kind::Expression }));
    }
    /// Does error `e` in `part` come from what is left out?
    fn follows(&self, e: &CompileError, part: Option<Part>) -> bool {
        let g = self.g;
        if g.is_consequence(e) || part.is_some_and(|part| g.names_lost(part.from, part.to)) {
            return true;
        }
        if self.parts.is_empty() {
            return false;
        }
        // A bound of `-> impl Tr`, and the value of the body has lost its type with a part of it. That of a body that
        // ends with `;` is `()` anyway.
        let of_unit = ["`()`", "`(): "].iter().any(|unit| e.msg.contains(unit));
        let has_value = g.tok(self.body + g.tok(self.body).payload() - 1) != k::SEMI;
        if e.tok < self.body && e.has_code("E0277") && of_unit && has_value {
            return true;
        }
        // It is about the tokens that stand there instead.
        let is_typed = |x: &Part| self.typed.iter().any(|typed| typed.0 == *x);
        if self.parts.iter().any(|x| (x.from + 1..x.to).contains(&e.tok) && !is_typed(x)) {
            return true;
        }
        // A block stands for the value of a `let` with an `else`.
        if e.msg.starts_with("right curly brace `}` before `else`") {
            return true;
        }
        let token = |word: &str| g.syms.find(word).map(|name| crate::lex::tok(k::IDENT, name));
        let said = |word: &str| token(word).is_some_and(|word| self.is_open(word, e.tok));
        // What a name means depends on no type; only the variable itself may be gone.
        if crate::lenient::is_of_name(e) {
            return words(&e.msg).into_iter().any(said);
        }
        let label = e.more.as_ref().map_or("", |more| &more.label);
        let syntax = e.msg.starts_with("expected ") && e.code().is_none();
        let unknown = |text: &str| text.contains("found `_`") || text.contains("expected `_`") || text.contains("& _`");
        // What is no closure, and is not known whole: its text may be the one that was left out.
        let is_signature = e.msg.contains("` signature, found `") && crate::wording::names_unknown(&e.msg);
        let told = self.unknown_told && crate::wording::names_unknown(label);
        if unknown(&e.msg) || unknown(label) || is_signature || told {
            return true;
        }
        // "cannot apply unary operator `!`" names no type.
        let is_of_sign = e.has_code("E0600") && !e.msg.ends_with("type `!`");
        if syntax || !is_of_sign && names_never(&e.msg) || names_never(label) || e.msg.contains("`~`") {
            return true;
        }
        if words(&e.msg).into_iter().any(said) {
            return true;
        }
        // An argument of something whose type is not known.
        if call_of(g, e.tok).is_some_and(|open| self.is_open(g.tok(open - 1), open - 1)) {
            return true;
        }
        // An array whose element was wrong: the type of the element was a guess.
        let holds_left = |open: u32| {
            let close = open + g.tok(open).payload();
            self.parts.iter().any(|x| open < x.from && x.to <= close)
        };
        if e.has_code("E0308") && g.tok(e.tok).kind() == k::LB && holds_left(e.tok) {
            return true;
        }
        if e.has_code("E0308") && self.untyped.iter().any(|(from, to)| (*from..*to).contains(&e.tok)) {
            return true;
        }
        let Some(part) = part else { return false };
        // A closure that gives what is left out has no type yet.
        let gives_left = |(_, end): (u32, u32)| self.parts.iter().any(|x| x.to == end);
        if e.has_code("E0308") && e.tok == part.from && closure_body(g, part.from, part.to).is_some_and(gives_left) {
            return true;
        }
        let names = |from: u32, to: u32| (from..to).map(|q| g.tok(q)).filter(|word| word.kind() == k::IDENT);
        let (from, to) = self.uses_of(part, e.tok);
        if (from..to).any(|q| g.tok(q).kind() == k::IDENT && self.is_open(g.tok(q), q)) {
            return true;
        }
        // What would tell the type may be gone.
        (e.has_code("E0275") || e.msg.starts_with("type annotations needed"))
            && names(part.from, part.to).any(|name| self.parts.iter().any(|x| names(x.from, x.to).any(|y| y == name)))
    }
    /// Has the variable that `word` names at `at` no type?
    fn is_open(&self, word: u32, at: u32) -> bool {
        let g = self.g;
        // Another `let` between may have given it a new meaning.
        let anew = |open: &Open| {
            (open.from + 1..at).filter(|q| g.tok(*q) == kw(s::LET)).any(|start| {
                let end = flat(g, start, open.to).find(|q| matches!(g.tok(*q), k::COLON | k::EQ | k::SEMI));
                let behind = flat(g, start, open.to).find(|q| g.tok(*q) == k::SEMI);
                let is_named = end.is_some_and(|end| (start..end).any(|q| g.tok(q) == word));
                let is_left = self.parts.iter().any(|part| part.from == start);
                is_named && !is_left && behind.is_some_and(|end| end < at) && block_end(g, start) > at
            })
        };
        let holds = |open: &Open| open.word == word && (open.from..open.to).contains(&at) && !anew(open);
        self.open.iter().any(holds)
    }
    /// The tokens from which an error at `at` in `part` may follow: of a pattern the value that it is for, as the names
    /// in it are new.
    fn uses_of(&self, part: Part, at: u32) -> (u32, u32) {
        let g = self.g;
        let is_let = part.kind == Kind::Statement && g.tok(part.from) == kw(s::LET);
        if part.kind != Kind::Pattern && !is_let {
            return (part.from, part.to);
        }
        let start = part.from + u32::from(is_let);
        let ends = |q: &u32| matches!(g.tok(*q), k::COLON | k::EQ | k::FATARROW) || g.tok(*q) == kw(s::IN);
        let behind = flat(g, start, block_end(g, start)).find(ends).unwrap_or(start);
        if !(start..behind).contains(&at) {
            return (part.from, part.to);
        }
        let Some(value) = crate::spans::matched_value(g, start).filter(|value| *value != start) else {
            return (start, start);
        };
        let ends = |q: &u32| matches!(g.tok(*q).kind(), k::LC | k::SEMI) || g.tok(*q) == kw(s::ELSE);
        (value, flat(g, value, block_end(g, value)).find(ends).unwrap_or(value + 1))
    }
    /// `ty`: the type that it has all the same, if that is known.
    fn leave_out(&mut self, part: Part, ty: Option<Ty>) {
        let g = self.g;
        let Part { from, to, kind } = part;
        let mut put = |at: u32, token: u32| {
            // The tokens of the program are in place now.
            self.tokens.retain(|x| x.0 != at);
            self.tokens.push((at, token));
        };
        if matches!(kind, Kind::Pattern | Kind::Place) {
            // Braces that nothing stands before are no pattern of a program: `Fx::pat1` takes these for a `_`.
            if to - from == 1 {
                put(from, kw(s::UNDERSCORE));
            } else {
                (from + 1..to - 1).for_each(|at| put(at, k::SEMI));
                put(from, k::LC | (to - from - 1) << 6);
                put(to - 1, k::RC | (g.tok(to - 1) & !63));
            }
        } else if kind == Kind::Statement {
            for at in from + 1..to {
                put(at, k::SEMI);
            }
            put(
                from,
                if g.tok(from) == kw(s::LET) {
                    k::SEMI
                } else {
                    odd::ANYTHING
                },
            );
        } else {
            match to - from {
                1 => put(from, odd::ANYTHING),
                2 => {
                    put(from, k::BANG);
                    put(from + 1, odd::ANYTHING);
                }
                n => {
                    (from + 1..to - 2).for_each(|at| put(at, k::SEMI));
                    put(from, k::LC | (n - 1) << 6);
                    put(to - 2, odd::ANYTHING);
                    put(to - 1, k::RC | (g.tok(to - 1) & !63));
                }
            }
        }
        self.parts.push(part);
        match ty {
            Some(ty) => self.typed.push((part, if to - from <= 2 { to - 1 } else { to - 2 }, ty)),
            None => self.open.extend(names_without_type(g, part)),
        }
    }
}

/// The type of `part`, a call or `S { .. }`, that it has whatever its arguments or fields are: error `e` is about
/// these.
fn known_result(fx: &mut Fx, e: &CompileError, part: Option<Part>) -> Option<Ty> {
    const INSIDE: [&str; 9] = ["E0026", "E0057", "E0061", "E0063", "E0133", "E0277", "E0451", "E0560", "E0062"];
    let part = part.filter(|part| part.kind == Kind::Expression)?;
    if !INSIDE.iter().any(|code| e.has_code(code)) {
        return None;
    }
    let g = fx.g;
    let close = part.to - 1;
    let ty = fx.results.iter().rev().find(|x| x.0 == close)?.1;
    if crate::spans::primary_start(g, open_of(g, close)) != part.from {
        return None;
    }
    let ty = guard(|| fx.norm(ty, true)).ok()?;
    // Types of one reading mean nothing in the next.
    (!ty.is_local() && ty != t::NEVER && !g.hasc(ty)).then_some(ty)
}

/// The first token of the `match` and that behind it, if the value of an arm begins at `q`.
pub fn match_of_arm(g: &G, q: u32) -> Option<(u32, u32)> {
    if g.tok(q - 1) != k::FATARROW {
        return None;
    }
    let mut p = q - 1;
    while g.tok(p).kind() != k::LC {
        p = if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC) {
            open_of(g, p)
        } else {
            p
        } - 1;
    }
    let word = head_words(g, p).iter().position(|word| *word == kw(s::MATCH))?;
    Some((p - 1 - word as u32, p + g.tok(p).payload() + 1))
}

/// The names that `let` binds, if `part` is that statement or its value and it gives no type.
fn names_without_type(g: &G, part: Part) -> Vec<Open> {
    let named = |from: u32, end: u32, to: u32| {
        let names = (from..end).map(|q| g.tok(q)).filter(|word| word.kind() == k::IDENT);
        names.map(move |word| Open { word, from, to })
    };
    // Not those of types and variants.
    let is_new = |open: &Open| !g.name(open.word.payload()).starts_with(char::is_uppercase);
    if part.kind == Kind::Pattern {
        return named(part.from, part.to, scope_end(g, part.to)).filter(is_new).collect();
    }
    if part.kind == Kind::Place {
        return vec![];
    }
    let start = if part.kind == Kind::Statement {
        Some(part.from)
    } else {
        crate::spans::untyped_let(g, part.from).map(|q| q - 1)
    };
    let Some(start) = start.filter(|q| g.tok(*q) == kw(s::LET)) else {
        return vec![];
    };
    let end = |q: u32| matches!(g.tok(q).kind(), k::COLON | k::EQ | k::SEMI | k::EOF);
    // Not the `:` in `S { a: b }`, nor what the type names.
    let end = flat(g, start, part.to).find(|q| end(*q)).unwrap_or(part.to);
    named(start, end, block_end(g, start)).filter(is_new).collect()
}

/// Where the names end that a pattern binds which ends at `behind`: that of an arm, or of an `if let` and the like.
fn scope_end(g: &G, behind: u32) -> u32 {
    let end = block_end(g, behind);
    let find = |from: u32, kind: u32| flat(g, from, end).find(|q| g.tok(*q).kind() == kind);
    let is_arm = g.tok(behind) == k::FATARROW || g.tok(behind) == kw(s::IF);
    let arrow = flat(g, behind, end).find(|q| g.tok(*q) == k::FATARROW).filter(|_| is_arm);
    match arrow {
        Some(arrow) if g.tok(arrow + 1).kind() != k::LC => find(arrow, k::COMMA).unwrap_or(end),
        arrow => find(arrow.unwrap_or(behind), k::LC).map_or(end, |open| open + g.tok(open).payload()),
    }
}

/// Puts the parts around `q` in the block at `open` into `parts`, from the outside in.
fn in_block(g: &G, open: u32, q: u32, parts: &mut Vec<Part>) {
    let close = open + g.tok(open).payload();
    let mut p = open + 1;
    while p < close {
        if g.tok(p) == k::SEMI {
            p += 1;
            continue;
        }
        let Ok(end) = guard(|| g.skip_stmt(p, close)) else {
            return;
        };
        if end <= p {
            return;
        }
        if q >= end {
            p = end;
            continue;
        }
        let word = g.tok(p);
        let items =
            [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::MOD, s::USE, s::CONST, s::STATIC, s::TYPE, s::PUB];
        if items.iter().any(|item| word == kw(*item)) || word == k::HASH {
            return;
        }
        let ended = g.tok(end - 1) == k::SEMI;
        if ended || word == kw(s::LET) {
            parts.push(Part { from: p, to: end, kind: Kind::Statement });
        } else {
            parts.push(Part { from: p, to: end, kind: Kind::Expression });
        }
        if word == kw(s::LET) {
            let Some(from) = let_value(g, p, end) else { return };
            // The `else` of a `let` stands behind no `}`, that of an `if` does.
            let of_let = |q: u32| g.tok(q) == kw(s::ELSE) && g.tok(q - 1).kind() != k::RC;
            let to = flat(g, from, end).find(|q| g.tok(*q) == k::SEMI || of_let(*q)).unwrap_or(end);
            if q >= from && q < to {
                parts.push(Part { from, to, kind: Kind::Expression });
                in_expression(g, from, to, q, parts);
            }
        } else {
            in_expression(g, p, end - ended as u32, q, parts);
        }
        return;
    }
}

/// Where the value of the `let` at `p` begins. The type before it may have `=` in it, too, as `dyn Iterator<Item =
/// u8>`.
fn let_value(g: &G, p: u32, end: u32) -> Option<u32> {
    let mut depth = 0;
    flat(g, p, end)
        .find(|q| {
            depth += match g.tok(*q) {
                k::LT => 1,
                k::GT => -1,
                k::SHR => -2,
                _ => 0,
            };
            depth == 0 && g.tok(*q) == k::EQ
        })
        .map(|q| q + 1)
}

/// The tokens `from..to` that are in no bracket between, but the brackets themselves.
fn flat(g: &G, from: u32, to: u32) -> impl Iterator<Item = u32> + '_ {
    let mut p = from;
    std::iter::from_fn(move || {
        let at = p;
        if at >= to {
            return None;
        }
        p += if opens(g.tok(at)) { g.tok(at).payload() } else { 0 } + 1;
        Some(at)
    })
}

/// What rustc marks beside a wrong pattern at `q`, or a wrong part of one: the value that it is for, or what tells the
/// type of that. `matched`: the name of this type.
fn beside_pattern(g: &G, body: u32, q: u32, matched: impl FnOnce() -> Option<String>) -> Option<(u32, Extent, String)> {
    if q <= body || q >= body + g.tok(body).payload() {
        return None;
    }
    let mut parts = vec![];
    in_block(g, body, q, &mut parts);
    let is_let = |part: &&Part| part.kind == Kind::Statement && g.tok(part.from) == kw(s::LET);
    let pattern = parts.iter().rev().find(|part| part.kind == Kind::Pattern || is_let(part))?;
    let ends = |p: &u32| matches!(g.tok(*p), k::COLON | k::EQ | k::FATARROW) || g.tok(*p) == kw(s::IN);
    let start = pattern.from + u32::from(pattern.kind == Kind::Statement);
    let end = flat(g, start, body + g.tok(body).payload()).find(ends)?;
    if q < start || q >= end {
        return None;
    }
    if g.tok(end) == k::COLON {
        return Some((end + 1, Extent::Type, "expected due to this".into()));
    }
    let value = match g.tok(end) {
        k::FATARROW => match_of_arm(g, end + 1)?.0,
        _ => end,
    } + 1;
    let what = if g.tok(end) == kw(s::IN) {
        "this is an iterator with items of type"
    } else {
        "this expression has type"
    };
    Some((value, Extent::Scrutinee, format!("{what} `{}`", matched()?)))
}

/// The pattern behind a `let` in a condition, or behind `for`, that has token `q`.
fn pattern_of(g: &G, from: u32, to: u32, q: u32) -> Option<Part> {
    let word = flat(g, from, to)
        .take_while(|p| *p < q)
        .filter(|p| [kw(s::LET), kw(s::FOR)].contains(&g.tok(*p)))
        .last()?;
    let end = if g.tok(word) == kw(s::LET) { k::EQ } else { kw(s::IN) };
    let end = flat(g, word, to).find(|p| g.tok(*p) == end)?;
    (q < end).then_some(Part { from: word + 1, to: end, kind: Kind::Pattern })
}

/// The parts around `q` of the pattern `(a, b)` or `[a, b]` at `open`, which stands before the `=` of an assignment.
fn in_places(g: &G, open: u32, q: u32, parts: &mut Vec<Part>) {
    let close = open + g.tok(open).payload();
    let found = list(g, open + 1, close)
        .into_iter()
        .map(|from| (from, part_end(g, from, close)));
    for (from, to) in found.filter(|(from, to)| (*from..*to).contains(&q)) {
        parts.push(Part { from, to, kind: Kind::Place });
        if matches!(g.tok(from).kind(), k::LP | k::LB) && g.behind_tree(from) == to {
            in_places(g, from, q, parts);
        }
    }
}

/// The same for the expression `from..to`.
fn in_expression(g: &G, from: u32, to: u32, q: u32, parts: &mut Vec<Part>) {
    if matches!(g.tok(from).kind(), k::LP | k::LB) && g.tok(g.behind_tree(from)) == k::EQ && q < g.behind_tree(from) {
        in_places(g, from, q, parts);
        return;
    }
    if let Some(pattern) = pattern_of(g, from, to, q) {
        parts.push(pattern);
        return;
    }
    if let Some((from, to)) = closure_body(g, from, to).or_else(|| condition(g, from, to, q)) {
        if (from..to).contains(&q) && g.tok(from).kind() != k::LC {
            parts.push(Part { from, to, kind: Kind::Expression });
            in_expression(g, from, to, q, parts);
            return;
        }
    }
    if let Some((from, to)) = operand(g, from, to, q) {
        parts.push(Part { from, to, kind: Kind::Expression });
    }
    let Some(open) = flat(g, from, to).find(|p| opens(g.tok(*p)) && *p < q && q < p + g.tok(*p).payload()) else {
        return;
    };
    // A macro takes tokens, not expressions, and `S::<{ N }>` has a type that depends on the value.
    if matches!(g.tok(open - 1), k::BANG | k::LT) || g.tok(open - 1).kind() == k::MACID {
        return;
    }
    let close = open + g.tok(open).payload();
    if g.tok(open).kind() != k::LC {
        // `[u8; 5]`, or a bracket in a pattern or a type.
        let before: Vec<u32> = flat(g, from, open).map(|p| g.tok(p)).collect();
        let bars = before.iter().filter(|word| **word == k::OR).count();
        let of_let = before
            .iter()
            .rposition(|word| *word == kw(s::LET))
            .is_some_and(|i| !before[i..].contains(&k::EQ));
        if bars % 2 == 1 || of_let || flat(g, open + 1, close).any(|p| g.tok(p) == k::SEMI) {
            return;
        }
        // Arguments, or the parts of a tuple or an array.
        for from in list(g, open + 1, close) {
            let to = part_end(g, from, close);
            if (from..to).contains(&q) {
                parts.push(Part { from, to, kind: Kind::Expression });
                in_expression(g, from, to, q, parts);
            }
        }
        return;
    }
    // The word that the `{` belongs to: the last one behind which no other block has ended.
    let words = [s::MATCH, s::IF, s::WHILE, s::FOR, s::LOOP, s::ELSE, s::UNSAFE, s::ASYNC, s::CONST];
    let head: Vec<u32> = flat(g, from, open).collect();
    let of = head
        .iter()
        .rev()
        .take_while(|p| g.tok(**p).kind() != k::LC)
        .find_map(|p| words.into_iter().find(|word| g.tok(*p) == kw(*word)));
    let named = matches!(g.tok(open - 1).kind(), k::IDENT | k::GT) || g.tok(open - 1) == kw(s::SELFTY);
    match of {
        Some(s::MATCH) => {
            let mut p = open + 1;
            while p < close {
                let Ok(end) = guard(|| g.skip_arm(p, close)) else {
                    return;
                };
                if end <= p {
                    return;
                }
                if q < end {
                    let Some(from) = flat(g, p, end).find(|q| g.tok(*q) == k::FATARROW).map(|q| q + 1) else {
                        return;
                    };
                    let end_of_guard = from - 1;
                    let to = end - (g.tok(end - 1) == k::COMMA) as u32;
                    let guard = flat(g, p, from).find(|q| g.tok(*q) == kw(s::IF));
                    let pattern = (p, guard.unwrap_or(from - 1));
                    let guard = guard.map(|word| word + 1).filter(|word| (*word..from - 1).contains(&q));
                    if let Some(from) = guard.filter(|word| g.tok(*word) != kw(s::LET)) {
                        let to = end_of_guard;
                        parts.push(Part { from, to, kind: Kind::Expression });
                        in_expression(g, from, to, q, parts);
                    }
                    if q < pattern.1 && g.tok(p) != k::HASH {
                        parts.push(Part { from: pattern.0, to: pattern.1, kind: Kind::Pattern });
                    }
                    if q >= from {
                        parts.push(Part { from, to, kind: Kind::Expression });
                        in_expression(g, from, to, q, parts);
                    }
                    return;
                }
                p = end;
            }
        }
        None if named => {
            // The fields of a struct.
            for field in list(g, open + 1, close) {
                // `S { a }`
                let is_short = field == q && matches!(g.tok(field + 1), t if t == k::COMMA || field + 1 == close);
                if is_short && g.tok(field).kind() == k::IDENT {
                    parts.push(Part { from: field, to: field + 1, kind: Kind::Expression });
                    return;
                }
                let from = field + 2;
                let to = part_end(g, from, close);
                if g.tok(field + 1) == k::COLON && (from..to).contains(&q) {
                    parts.push(Part { from, to, kind: Kind::Expression });
                    in_expression(g, from, to, q, parts);
                }
            }
        }
        _ => in_block(g, open, q, parts),
    }
}

/// The body of the closure `from..to`, if it is one.
fn closure_body(g: &G, from: u32, to: u32) -> Option<(u32, u32)> {
    let start = behind_parameters(g, from, to);
    (start != from && g.tok(start) != k::ARROW).then_some((start, to))
}

/// If `e` says of a closure that it gives another type than wanted: where the value is that it gives.
fn value_of_closure(g: &G, e: &CompileError) -> Option<u32> {
    if !e.has_code("E0308") || e.msg != "mismatched types" || e.at.is_some() || e.tok == 0 || e.tok >= crate::X0 {
        return None;
    }
    let label = &e.more.as_ref()?.label;
    if ["closure", "fn(", "fn pointer", "fn item"]
        .iter()
        .any(|word| label.contains(word))
        || !label.starts_with("expected ")
    {
        return None;
    }
    let end = guard(|| g.skip_expr(e.tok)).ok()?;
    let (start, _) = closure_body(g, e.tok, end)?;
    Some(crate::spans::innermost_tail(g, start))
}

/// Behind the parameters of a closure that begins at `from`; `from` itself if there is none.
pub fn behind_parameters(g: &G, from: u32, to: u32) -> u32 {
    let before = |q: &u32| [s::MOVE, s::STATIC, s::ASYNC].iter().any(|word| g.tok(*q) == kw(*word));
    let start = (from..to).find(|q| !before(q)).unwrap_or(to);
    match g.tok(start) {
        k::OROR => start + 1,
        k::OR => flat(g, start + 1, to).find(|q| g.tok(*q) == k::OR).map_or(from, |q| q + 1),
        _ => from,
    }
}

/// The condition of an `if` or `while` between `from` and `to` that has token `q`, but none with a `let`.
fn condition(g: &G, from: u32, to: u32, q: u32) -> Option<(u32, u32)> {
    let word = flat(g, from, to)
        .take_while(|p| *p < q)
        .filter(|p| [kw(s::IF), kw(s::WHILE)].contains(&g.tok(*p)))
        .last()?;
    let end = flat(g, word, to).find(|p| g.tok(*p).kind() == k::LC)?;
    (q < end && !flat(g, word, end).any(|p| g.tok(p) == kw(s::LET))).then_some((word + 1, end))
}

/// The operand with token `q` of the binary operations in `from..to`, if there are any.
fn operand(g: &G, from: u32, to: u32, q: u32) -> Option<(u32, u32)> {
    let words = [s::IF, s::WHILE, s::MATCH, s::FOR, s::AS, s::RETURN, s::BREAK, s::LET, s::MOVE];
    let no_operation = |p: u32| g.tok(p) == k::HASH || words.iter().any(|word| g.tok(p) == kw(*word));
    if behind_parameters(g, from, to) != from || flat(g, from, to).any(no_operation) {
        return None;
    }
    let sign = |p: &u32| {
        let word = g.tok(*p);
        *p > from && word.kind() == word && crate::fx::prec(word) != 0 && crate::spans::ends_operand(g.tok(*p - 1))
    };
    let before = of_expression(g, from, to)
        .take_while(|p| *p < q)
        .filter(sign)
        .last()
        .map(|p| p + 1);
    let behind = of_expression(g, from, to).filter(|p| *p > q).find(sign);
    (!sign(&q) && (before.is_some() || behind.is_some())).then_some((before.unwrap_or(from), behind.unwrap_or(to)))
}

/// Where the parts begin that commas between `from` and `to` separate.
pub fn list(g: &G, from: u32, to: u32) -> Vec<u32> {
    std::iter::successors(Some(from), |p| Some(part_end(g, *p, to) + 1))
        .take_while(|p| *p < to)
        .collect()
}

/// The comma that ends the expression at `from`, or `close`. Those between the parameters of a closure do not count.
pub fn part_end(g: &G, from: u32, close: u32) -> u32 {
    let start = behind_parameters(g, from, close);
    of_expression(g, start, close).find(|q| g.tok(*q) == k::COMMA).unwrap_or(close)
}

/// As `flat`, and without what is between the `<` and `>` of generic arguments, as `f::<A, B>` and `<T as Trait>::f`.
fn of_expression(g: &G, from: u32, to: u32) -> impl Iterator<Item = u32> + '_ {
    let mut behind = from;
    flat(g, from, to).filter(move |q| {
        if *q < behind {
            return false;
        }
        if g.tok(*q) == k::LT && (*q == from || !crate::spans::ends_operand(g.tok(*q - 1))) {
            behind = guard(|| g.skip_angles(*q)).unwrap_or(*q);
        }
        true
    })
}

/// Is one of the types in `text` the one that stands for those left out?
fn names_never(text: &str) -> bool {
    text.split('`').skip(1).step_by(2).any(|quoted| {
        let quoted = quoted.as_bytes();
        (0..quoted.len()).any(|i| {
            quoted[i] == b'!'
                && !quoted.get(i + 1).is_some_and(|c| matches!(c, b'=' | b'(' | b'['))
                && (i == 0 || !quoted[i - 1].is_ascii_alphanumeric())
        })
    })
}

/// The names in the quoted parts of a message.
pub fn words(text: &str) -> Vec<&str> {
    let quoted = text.split('`').skip(1).step_by(2);
    quoted
        .flat_map(|part| part.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .filter(|word| !word.is_empty())
        .collect()
}
