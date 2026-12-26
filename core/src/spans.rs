//! Where rustc says that something is wrong: at the beginning of the expression or item that its message is about. What
//! finds an error knows a token of that, often the last one. The rest is read again here, from the tokens, once an error
//! is certain.
use crate::attr::{head_of, open_of};
use crate::glob::*;
use crate::lex::{k, kw, odd, s};

/// Where an error with this first line begins that was found at token `q`.
#[cold]
pub fn begin(g: &G, msg: &str, q: u32) -> u32 {
    let starts = |texts: &[&str]| texts.iter().any(|text| msg.starts_with(text));
    if q < 2 || q >= crate::X0 {
        return q;
    }
    if starts(&["not all trait items implemented", "conflicting implementations of trait"]) {
        return impl_start(g, q);
    }
    if starts(&["duplicate definitions with name"]) || msg.contains("is not a member of trait") {
        return head_of(g, q);
    }
    if msg.contains("is not dyn compatible") && g.tok(q) == kw(s::DYN) {
        return if in_body(g, q) { behind_dyn(g, q) } else { q };
    }
    if starts(&["cannot transmute between types"]) && g.tok(q) & 63 == k::RP {
        return primary_start(g, q + 1);
    }
    if crate::codes::of(msg) == Some("E0080") {
        return evaluated(g, q);
    }
    if starts(&["attempt to ", "index out of bounds", "this arithmetic operation", "this operation will panic"]) {
        return operation_start(g, q);
    }
    if starts(&["type mismatch resolving"]) || crate::codes::of(msg) == Some("E0277") {
        return argument(g, q, NONE);
    }
    if starts(&["temporary value dropped while borrowed"]) && g.tok(q) == k::AND {
        return if g.tok(q + 1) == kw(s::MUT) { q + 2 } else { q + 1 };
    }
    if (starts(&["use of unstable library feature"]) || msg.ends_with("defined multiple times")) && in_use(g, q) {
        return path_start(g, q);
    }
    q
}

/// Where the evaluation of a constant failed: a call or operation, or if only its name is known all of its value.
fn evaluated(g: &G, q: u32) -> u32 {
    let word = (q - 2..q).any(|p| g.tok(p) == kw(s::CONST) || g.tok(p) == kw(s::STATIC));
    if !word || g.tok(q) & 63 == k::LC || g.tok(q - 1) & 63 == k::LC {
        return operation_start(g, q);
    }
    let mut p = q;
    while !matches!(g.tok(p) & 63, k::EQ | k::SEMI | k::EOF | k::GAP) {
        p += if crate::mac::opens(g.tok(p)) { g.tok(p) >> 6 } else { 0 } + 1;
    }
    if g.tok(p) == k::EQ {
        p + 1
    } else {
        q
    }
}

/// What the `panic!` whose code `~n (message, arguments)` is at `q` says.
#[cold]
pub fn panic_text(g: &G, q: u32) -> Option<String> {
    let (what, open) = (g.tok(q + 1) >> 6, q + 2);
    let end = open + (g.tok(open) >> 6);
    if what == 4 {
        let mut text = "assertion failed: ".to_string();
        g.write_text(open + 1, end, &mut text);
        return Some(text);
    }
    let unreachable = "internal error: entered unreachable code";
    if open + 1 == end {
        return Some(if what == 1 { unreachable } else { "explicit panic" }.into());
    }
    let first = (open + 1..end).find(|q| g.tok(*q) & 63 != k::NTO)?;
    if g.tok(first) & 63 != k::STR {
        return None;
    }
    let text = String::from_utf8(crate::attrform::text(g, first)).ok()?;
    let plain = text.replace("{{", "").replace("}}", "");
    if plain.contains('{') {
        return None;
    }
    let text = text.replace("{{", "{").replace("}}", "}");
    Some(if what == 1 { format!("{unreachable}: {text}") } else { text })
}

/// The first word of the impl that has token `q` in its head.
fn impl_start(g: &G, q: u32) -> u32 {
    let mut p = q;
    while g.tok(p) != kw(s::IMPL) {
        if matches!(g.tok(p) & 63, k::SEMI | k::LC | k::RC | k::EOF | k::GAP) || p == 0 {
            return q;
        }
        p -= 1;
    }
    head_of(g, p)
}

/// Is `q` in the body of a fn or the value of a constant?
fn in_body(g: &G, q: u32) -> bool {
    let mut p = q - 1;
    loop {
        match g.tok(p) & 63 {
            k::RP | k::RB | k::RC | k::NTC => p = open_of(g, p),
            k::EQ => return true,
            k::LC => {
                let mut head = p - 1;
                while !matches!(g.tok(head) & 63, k::SEMI | k::LC | k::RC | k::EOF | k::GAP) {
                    if g.tok(head) == kw(s::FN) {
                        return true;
                    }
                    head -= 1;
                }
            }
            k::EOF | k::GAP => return false,
            _ => {}
        }
        if p < 2 {
            return false;
        }
        p -= 1;
    }
}

/// `Trait` of `dyn for<'a> Trait` at `q`.
fn behind_dyn(g: &G, q: u32) -> u32 {
    if g.tok(q + 1) == kw(s::FOR) && g.tok(q + 2) & 63 == k::LT {
        g.skip_angles(q + 2)
    } else {
        q + 1
    }
}

/// The first segment of the path whose name is at `q`.
pub fn path_start(g: &G, mut q: u32) -> u32 {
    while g.tok(q - 1) == k::PATH && matches!(g.tok(q - 2) & 63, k::IDENT | k::KW) {
        q -= 2;
    }
    if g.tok(q - 1) == k::PATH {
        q - 1
    } else {
        q
    }
}

/// Is `q` a name in a `use`?
pub fn in_use(g: &G, mut q: u32) -> bool {
    loop {
        q -= 1;
        match g.tok(q) {
            t if t == kw(s::USE) => return true,
            t if matches!(t & 63, k::IDENT | k::KW | k::PATH | k::COMMA | k::LC | k::STAR) => {}
            _ => return false,
        }
    }
}

/// Can an operand end with this token?
fn ends_operand(t: u32) -> bool {
    let word = t & 63 == k::KW && [s::SELF, s::SELFTY, s::AWAIT, s::TRUE, s::FALSE].iter().any(|w| t == kw(*w));
    word || matches!(t & 63, k::IDENT | k::INT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC) || t == odd::QUEST
}

/// The `<` for the `>` at `q`.
fn open_angle(g: &G, q: u32) -> u32 {
    let (mut p, mut depth) = (q, 0);
    loop {
        match g.tok(p) & 63 {
            k::GT => depth += 1,
            k::SHR => depth += 2,
            k::LT => depth -= 1,
            k::SHL => depth -= 2,
            k::RP | k::RB | k::RC => p = open_of(g, p),
            k::SEMI | k::EOF | k::GAP => return q,
            _ => {}
        }
        if depth <= 0 {
            return p;
        }
        p -= 1;
    }
}

/// Where the operand begins whose last token is before `end`, without the operators in front of it: `a.b(1)[2]?`.
pub fn primary_start(g: &G, end: u32) -> u32 {
    let mut q = end - 1;
    loop {
        let t = g.tok(q);
        if matches!(t & 63, k::RP | k::RB | k::RC | k::NTC) {
            q = open_of(g, q);
            let before = g.tok(q - 1);
            if before == k::BANG && g.tok(q - 2) & 63 == k::MACID {
                q -= 2;
            } else if t & 63 == k::RC || !(ends_operand(before) || matches!(before, k::GT | k::SHR)) {
                return q;
            } else {
                q -= 1;
                continue;
            }
        } else if matches!(t, k::GT | k::SHR) {
            q = open_angle(g, q);
        } else if t == odd::QUEST {
            q -= 1;
            continue;
        }
        if !matches!(g.tok(q - 1), k::DOT | k::PATH) || !ends_operand(g.tok(q - 2)) && !matches!(g.tok(q - 2), k::GT) {
            return q;
        }
        q -= 2;
    }
}

/// The same with the operators in front of it, `-a.b` and `&mut *c`.
pub fn operand_start(g: &G, end: u32) -> u32 {
    let mut q = primary_start(g, end);
    loop {
        let before = if g.tok(q - 1) == kw(s::MUT) { q - 2 } else { q - 1 };
        let prefix = matches!(g.tok(before), k::MINUS | k::BANG | k::STAR | k::AND);
        if !prefix || ends_operand(g.tok(before - 1)) {
            return q;
        }
        q = before;
    }
}

/// The start of the binary operation, or the index, that has token `q` in its right operand or right behind that.
fn operation_start(g: &G, q: u32) -> u32 {
    // Which operator?
    let mut right = q;
    if !ends_operand(g.tok(q - 1)) || !matches!(g.tok(q) & 63, k::SEMI | k::COMMA | k::RP | k::RB | k::RC) {
        while crate::fx::prec(g.tok(right - 1) & 63) != 0 && !ends_operand(g.tok(right - 2)) {
            right -= 1;
        }
    } else {
        right = operand_start(g, q);
    }
    let sign = g.tok(right - 1);
    if sign & 63 == k::LB && ends_operand(g.tok(right - 2)) {
        return primary_start(g, right - 1);
    }
    let level = if sign & 63 == sign { crate::fx::prec(sign) } else { 0 };
    if level == 0 {
        // What a block ends with.
        if sign & 63 == k::SEMI && g.tok(q) & 63 == k::RC {
            return operation_start(g, q + 1);
        }
        return if ends_operand(g.tok(q - 1)) && g.tok(q) & 63 == k::RP { primary_start(g, q + 1) } else { right };
    }
    let mut left = operand_start(g, right - 1);
    while ends_operand(g.tok(left - 2)) && (g.tok(left - 1) & !63) == 0 && crate::fx::prec(g.tok(left - 1)) >= level {
        left = operand_start(g, left - 1);
    }
    // `(a / b)` as a whole.
    let open = left - 1;
    let alone = g.tok(open) & 63 == k::LP && !ends_operand(g.tok(open - 1)) && g.tok(open - 1) & 63 != k::BANG;
    let close = open + (g.tok(open) >> 6);
    if alone && operand_start(g, close) == right {
        open
    } else {
        left
    }
}

/// What is wrong with a call whose `)` is at `q` is wrong with one argument, or with what `f::<T>()` says that a
/// parameter is: that whose type has the bound with trait `tr`, or if that is `NONE` any bound. Else with the fn.
#[cold]
pub fn argument(g: &G, q: u32, tr: u32) -> u32 {
    if g.tok(q) & 63 != k::RP {
        return q;
    }
    let open = open_of(g, q);
    let args = list(g, open + 1, q);
    let turbofish = matches!(g.tok(open - 1), k::GT | k::SHR);
    let angle = if turbofish { open_angle(g, open - 1) } else { open };
    let turbofish = turbofish && g.tok(angle - 1) == k::PATH;
    let name = if turbofish { angle - 2 } else { open - 1 };
    if g.tok(name) & 63 != k::IDENT {
        return if args.len() == 1 { args[0] } else { named_type(g, open) };
    }
    let method = g.tok(name - 1) == k::DOT;
    if let Some(f) = the_fn(g, g.tok(name) >> 6) {
        if let Some(param) = bounded(g, f, tr) {
            let skip = (method && f.has_self) as usize;
            let mut with = (0..f.nparams as usize)
                .filter(|i| g.mentions(g.tylist[f.params as usize + i], &|p| p == param))
                .filter_map(|i| args.get(i.wrapping_sub(skip)));
            if let (Some(arg), None) = (with.next(), with.next()) {
                return *arg;
            }
            let given = if turbofish { list(g, angle + 1, open - 1) } else { vec![] };
            let lifetimes = given.iter().filter(|q| g.tok(**q) & 63 == k::LIFE).count();
            if let Some(of_fn) = (param as usize).checked_sub(f.nig as usize) {
                if let Some(ty) = given.get(lifetimes + of_fn) {
                    return *ty;
                }
            }
        }
    }
    if args.len() == 1 && !turbofish {
        return args[0];
    }
    if turbofish {
        return *list(g, angle + 1, open - 1).last().unwrap_or(&q);
    }
    if method {
        name
    } else {
        named_type(g, open)
    }
}

/// Where the parts between `start` and `end` begin that commas separate.
fn list(g: &G, start: u32, end: u32) -> Vec<u32> {
    let (mut parts, mut p, mut depth) = (vec![], start, 0);
    while p < end {
        if parts.is_empty() || depth == 0 && g.tok(p - 1) == k::COMMA {
            parts.push(p);
        }
        match g.tok(p) {
            k::LT => depth += 1,
            k::GT => depth -= 1,
            k::SHR => depth -= 2,
            word if crate::mac::opens(word) => p += word >> 6,
            _ => {}
        }
        p += 1;
    }
    // `a < b` is no bracket.
    if depth != 0 {
        parts.truncate(1);
    }
    parts
}

/// The only fn of this crate with that name.
fn the_fn(g: &G, name: u32) -> Option<&Func> {
    let mut found = (g.base.fns as usize..g.fns.len()).map(|i| g.fns.at(i)).filter(|f| f.name == name);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The parameter of `f` that has a bound with trait `tr`, if it is only one.
fn bounded(g: &G, f: &Func, tr: u32) -> Option<u32> {
    let mut param = None;
    for b in g.bounds.slice(f.b0 as usize, f.nb as usize) {
        if tr != NONE && b.tr != tr || tr == NONE && g.traits[b.tr as usize].name == s::SIZED {
            continue;
        }
        let me = g.trargs(b.tr, &b.args)[0];
        if let Tk::Param(i) = g.tys[(me & BASE) as usize] {
            if param.is_some_and(|other| other != i) {
                return None;
            }
            param = Some(i);
        }
    }
    param
}

/// `T` of `<T as Trait>::f(`, whose bracket is at `open`; else the `)` of that.
fn named_type(g: &G, open: u32) -> u32 {
    let start = primary_start(g, open);
    if g.tok(start) == k::LT {
        start + 1
    } else {
        open + (g.tok(open) >> 6)
    }
}

/// The type of parameter `i` in the list whose `(` is at `sig`, or of the result behind it if there are not as many.
#[cold]
pub fn sig_type(g: &G, sig: u32, i: u32) -> u32 {
    let end = sig + (g.tok(sig) >> 6);
    let (mut q, mut n, mut start, mut depth) = (sig + 1, 0, sig + 1, 0);
    let type_at = |start: u32, end: u32| (start..end).find(|q| g.tok(*q) == k::COLON).map_or(start, |q| q + 1);
    while q < end {
        match g.tok(q) & 63 {
            k::LP | k::LB | k::LC | k::NTO => q += g.tok(q) >> 6,
            k::LT => depth += 1,
            k::GT => depth -= 1,
            k::SHR => depth -= 2,
            k::COMMA if depth == 0 => {
                if n == i {
                    return type_at(start, q);
                }
                n += 1;
                start = q + 1;
            }
            _ => {}
        }
        q += 1;
    }
    if n == i && start < end {
        type_at(start, end)
    } else if g.tok(end + 1) == k::ARROW {
        end + 2
    } else {
        sig - 1
    }
}
