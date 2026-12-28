//! Where rustc says that something is wrong: at the beginning of the expression or item that its message is about. What
//! finds an error knows a token of that, often the last one. The rest is read again here, from the tokens, once an
//! error is certain.
use crate::attr::{head_of, open_of};
use crate::fail::unless_wrong;
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, odd, s, tok};
use crate::marks::Extent;

/// Where an error with this first line begins that was found at token `q`.
#[cold]
pub fn begin(g: &G, msg: &str, q: u32) -> u32 {
    let starts = |texts: &[&str]| texts.iter().any(|text| msg.starts_with(text));
    if q < 2 || q >= crate::X0 {
        return q;
    }
    let of_impls = [
        "not all trait items implemented",
        "conflicting implementations of trait",
        "only traits defined in the current crate",
        "cross-crate traits with a default impl",
        "cannot define inherent `impl`",
        "no nominal type found for inherent implementation",
    ];
    if starts(&of_impls) {
        return impl_start(g, q);
    }
    if starts(&["duplicate definitions with name"]) || msg.contains("is not a member of trait") {
        return head_of(g, q);
    }
    if msg.contains("is not dyn compatible") && g.tok(q) == kw(s::DYN) {
        return if in_body(g, q) { behind_dyn(g, q) } else { q };
    }
    if starts(&["cannot transmute between types"]) && g.tok(q).kind() == k::RP {
        return primary_start(g, q + 1);
    }
    if crate::codes::of(msg) == Some("E0080") {
        return evaluated(g, q);
    }
    if starts(&["this arithmetic operation", "this operation will panic"]) {
        return ended_operation(g, q);
    }
    if starts(&["attempt to ", "index out of bounds"]) {
        return operation_start(g, q);
    }
    if starts(&["`main` has invalid return type"]) && g.tok(g.behind_tree(q)) == k::ARROW {
        return g.behind_tree(q) + 1;
    }
    if starts(&["the `?` operator can only be applied"]) && g.tok(q) == odd::QUEST {
        return primary_start(g, q + 1);
    }
    if crate::codes::of(msg) == Some("E0271") || crate::codes::of(msg) == Some("E0277") {
        return crate::sizeless::place(g, msg, argument(g, q, None));
    }
    if crate::codes::of(msg) == Some("E0308") {
        return value_start(g, q);
    }
    if starts(&["cannot move out of"]) && !msg.ends_with("because it is borrowed") {
        return matched_value(g, q).unwrap_or(q);
    }
    if starts(&["call to unsafe function"]) && g.tok(q).kind() == k::RP {
        return primary_start(g, q + 1);
    }
    if starts(&["temporary value dropped while borrowed"]) && g.tok(q) == k::AND {
        return if g.tok(q + 1) == kw(s::MUT) { q + 2 } else { q + 1 };
    }
    // A module that is not stable is told of itself.
    let last = g.tok(q + 1) != k::PATH || g.tok(q + 2).kind() == k::LC;
    let unstable = starts(&["use of unstable library feature"]) && last;
    let in_path = starts(&["use of unstable library feature"]) && g.tok(q - 1) == k::PATH && !in_use(g, q);
    if in_path || (unstable || msg.ends_with("defined multiple times")) && in_use(g, q) {
        return path_start(g, q);
    }
    let of_threads = [" cannot be sent between threads safely", " cannot be shared between threads safely"];
    if of_threads.iter().any(|end| msg.ends_with(end)) {
        return argument(g, q, None);
    }
    crate::marks::of(without_lint(msg)).map_or(q, |(extent, _)| start_for(g, extent, q))
}

/// A lint has its name behind its text until it is told: `text [name]`.
fn without_lint(msg: &str) -> &str {
    let is_name = |name: &str| name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_');
    let parts = msg.strip_suffix(']').and_then(|rest| rest.rsplit_once(" ["));
    parts.filter(|(_, name)| is_name(name)).map_or(msg, |(text, _)| text)
}

/// Where a mark of this extent begins, if the error is at `q`: that may be the name of an item, or the token behind a
/// value.
fn start_for(g: &G, extent: Extent, q: u32) -> u32 {
    let before = g.tok(q - 1);
    match extent {
        Extent::Attribute => attribute_around(g, q).unwrap_or(q),
        Extent::DefinitionAround => item_start(g, q),
        Extent::Path if g.tok(q).kind() == k::IDENT => path_start(g, q),
        Extent::Parameter => element_start(g, q),
        Extent::Type if before == odd::QUEST => q - 1,
        // The end of a range.
        Extent::Pattern if matches!(before, k::DOT2 | k::DOT2EQ) && ends_operand(g.tok(q - 2)) => q - 2,
        Extent::Expr => {
            let token = g.tok(q);
            let is_sign = token.kind() == token && crate::fx::prec(token) != 0 && ends_operand(before);
            if is_sign {
                left_operand(g, q)
            } else if token.kind() == k::RP {
                primary_start(g, q + 1)
            } else if matches!(token.kind(), k::LC | k::SEMI | k::COMMA | k::RC) && ends_operand(before) {
                crate::attr::start_of(g, q)
            } else {
                q
            }
        }
        _ => q,
    }
}

/// The `#` of the attribute that the token at `q` is in.
fn attribute_around(g: &G, q: u32) -> Option<u32> {
    if g.tok(q) == k::HASH {
        return Some(q);
    }
    let mut open = q;
    loop {
        open = crate::around::opener(g, open);
        match g.tok(open).kind() {
            k::LB if g.tok(open - 1) == k::HASH => return Some(open - 1),
            k::LB if g.tok(open - 1) == k::BANG && g.tok(open - 2) == k::HASH => return Some(open - 2),
            k::LB | k::LP => {}
            _ => return None,
        }
    }
}

/// The first token of the item whose name, or another token of its head, is at `q`, behind its attributes.
fn item_start(g: &G, q: u32) -> u32 {
    let mut start = q;
    loop {
        match g.tok(start - 1).kind() {
            k::SEMI | k::RC | k::LC | k::EOF => return start,
            k::RB if matches!(g.tok(open_of(g, start - 1) - 1), k::HASH | k::BANG) => return start,
            k::RP | k::RB => start = open_of(g, start - 1),
            _ => start -= 1,
        }
    }
}

/// Where the element begins of the list between `<` and `>` that the token at `q` is in.
fn element_start(g: &G, q: u32) -> u32 {
    let mut start = q;
    loop {
        match g.tok(start - 1) {
            k::COMMA | k::LT | k::EOF => return start,
            closes if matches!(closes.kind(), k::RP | k::RB | k::RC) => start = open_of(g, start - 1),
            opens if crate::mac::opens(opens) => return start,
            _ => start -= 1,
        }
    }
}

/// Where the evaluation of a constant failed: a call or operation, or if only its name is known all of its value.
fn evaluated(g: &G, q: u32) -> u32 {
    let word = (q - 2..q).any(|p| g.tok(p) == kw(s::CONST) || g.tok(p) == kw(s::STATIC));
    if !word || g.tok(q).kind() == k::LC || g.tok(q - 1).kind() == k::LC {
        return operation_start(g, q);
    }
    let mut p = q;
    while !matches!(g.tok(p).kind(), k::EQ | k::SEMI | k::EOF) {
        p += if crate::mac::opens(g.tok(p)) {
            g.tok(p).payload()
        } else {
            0
        } + 1;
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
    let (what, open) = (g.tok(q + 1).payload(), q + 2);
    let end = open + g.tok(open).payload();
    if what == 4 {
        let mut text = "assertion failed: ".to_string();
        g.write_text(open + 1, end, &mut text);
        return Some(text);
    }
    let unreachable = "internal error: entered unreachable code";
    if open + 1 == end {
        return Some(if what == 1 { unreachable } else { "explicit panic" }.into());
    }
    let first = (open + 1..end).find(|q| g.tok(*q).kind() != k::NTO)?;
    if g.tok(first).kind() != k::STR {
        return None;
    }
    let text = String::from_utf8(crate::attrform::text(g, first)).ok()?;
    let plain = text.replace("{{", "").replace("}}", "");
    if plain.contains('{') {
        return None;
    }
    let text = text.replace("{{", "{").replace("}}", "}");
    Some(if what == 1 {
        format!("{unreachable}: {text}")
    } else {
        text
    })
}

/// The value that the pattern around the name at `q` is for; of a parameter the pattern itself. None outside of one.
pub fn matched_value(g: &G, q: u32) -> Option<u32> {
    // The end of the pattern: `=`, `=>`, `|` or `:`, or that of the parameter.
    let (mut p, mut bar) = (q + 1, None);
    if g.tok(q) == k::STAR {
        return None;
    }
    loop {
        // No pattern goes on like that.
        if g.tok(p).kind() == k::IDENT && matches!(g.tok(p - 1).kind(), k::RC | k::IDENT) && p > q + 1 {
            p = bar?;
            break;
        }
        match g.tok(p).kind() {
            k::OR if bar.is_none() => bar = Some(p),
            k::FATARROW | k::EQ => break,
            k::KW if g.tok(p) == kw(s::IF) || g.tok(p) == kw(s::IN) => break,
            k::COLON if g.tok(p - 1).kind() != k::IDENT || p == q + 1 && g.tok(q - 1) == k::AND => break,
            k::IDENT | k::COMMA | k::AND | k::RP | k::RB | k::RC | k::DOT2 | k::COLON | k::PATH | k::OR => {}
            k::KW if [s::REF, s::MUT, s::UNDERSCORE].iter().any(|w| g.tok(p) == kw(*w)) => {}
            word if matches!(word, k::LP | k::LB | k::LC) => p += g.tok(p).payload(),
            // `|&x| ..`
            _ => {
                p = bar?;
                break;
            }
        }
        p += 1;
    }
    let (end, mut start) = (g.tok(p), q);
    // Its start.
    loop {
        let before = g.tok(start - 1);
        match before.kind() {
            k::SEMI | k::EOF => return None,
            k::RP | k::RB | k::RC | k::NTC => start = open_of(g, start - 1),
            k::KW if before == kw(s::LET) => return (end == k::EQ).then_some(p + 1),
            k::KW if before == kw(s::FOR) => return (end == kw(s::IN)).then_some(p + 1),
            k::OR if end == k::COLON || end == k::OR => return Some(start),
            k::LP if end == k::COLON && g.tok(start - 2).kind() == k::IDENT => return Some(start),
            k::LC if end == k::FATARROW || end == kw(s::IF) => {
                let words = head_words(g, start - 1);
                if let Some(back) = words.iter().position(|word| *word == kw(s::MATCH)) {
                    return Some(start - 1 - back as u32);
                }
                start -= 1;
            }
            _ => start -= 1,
        }
    }
}

/// The first word of the impl that has token `q` in its head.
pub fn impl_start(g: &G, q: u32) -> u32 {
    let mut p = q;
    while g.tok(p) != kw(s::IMPL) {
        if matches!(g.tok(p).kind(), k::SEMI | k::LC | k::RC | k::EOF) || p == 0 {
            return q;
        }
        p -= 1;
    }
    head_of(g, p)
}

/// Is `q` in the body of a fn or the value of a constant?
pub fn in_body(g: &G, q: u32) -> bool {
    let mut p = q - 1;
    loop {
        match g.tok(p).kind() {
            k::RP | k::RB | k::RC | k::NTC => p = open_of(g, p),
            k::EQ => return true,
            k::LC => {
                if head_words(g, p).contains(&kw(s::FN)) {
                    return true;
                }
            }
            k::EOF => return false,
            _ => {}
        }
        if p < 2 {
            return false;
        }
        p -= 1;
    }
}

/// The tokens of what the `{` at `open` belongs to, the last first.
pub fn head_words(g: &G, open: u32) -> Vec<u32> {
    (1..open)
        .rev()
        .map(|q| g.tok(q))
        .take_while(|word| !matches!(word.kind(), k::SEMI | k::LC | k::RC | k::EOF))
        .collect()
}

/// `Trait` of `dyn for<'a> Trait` at `q`.
fn behind_dyn(g: &G, q: u32) -> u32 {
    if g.tok(q + 1) == kw(s::FOR) && g.tok(q + 2).kind() == k::LT {
        g.skip_angles(q + 2)
    } else {
        q + 1
    }
}

/// The first segment of the path whose name is at `q`.
pub fn path_start(g: &G, mut q: u32) -> u32 {
    while g.tok(q - 1) == k::PATH && matches!(g.tok(q - 2).kind(), k::IDENT | k::KW) {
        q -= 2;
    }
    if g.tok(q - 1) == k::PATH {
        q - 1
    } else {
        q
    }
}

/// The closure that ends before the cursor `p`, behind a `}`, may be the last expression of a block that ends there.
#[cold]
pub fn closure_end(g: &G, p: u32) -> u32 {
    let head = head_words(g, open_of(g, p - 1));
    let own_body = matches!(head.first(), Some(&k::OR | &k::OROR)) || head.contains(&k::ARROW);
    if own_body {
        p
    } else {
        p - 1
    }
}

/// Is `q` a name in a `use`?
pub fn in_use(g: &G, mut q: u32) -> bool {
    loop {
        q -= 1;
        match g.tok(q) {
            t if t == kw(s::USE) => return true,
            t if matches!(t.kind(), k::IDENT | k::KW | k::PATH | k::COMMA | k::LC | k::STAR) => {}
            _ => return false,
        }
    }
}

/// Can an operand end with this token?
pub fn ends_operand(t: u32) -> bool {
    let word = t.kind() == k::KW && [s::SELF, s::SELFTY, s::AWAIT, s::TRUE, s::FALSE].iter().any(|w| t == kw(*w));
    word || matches!(t.kind(), k::IDENT | k::INT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC) || t == odd::QUEST
}

/// The `<` for the `>` at `q`.
pub fn open_angle(g: &G, q: u32) -> u32 {
    g.back(q + 1).angles().map_or(q, |(open, _)| open)
}
/// Does the `>` or `>>` at `q` end the arguments of a path, `f::<T>`? Else it is an operator.
fn ends_arguments(g: &G, q: u32) -> bool {
    matches!(g.tok(q), k::GT | k::SHR) && crate::attr::start_of_arguments(g, q, 0).is_some()
}

/// Where the operand begins whose last token is before `end`, without the operators in front of it: `a.b(1)[2]?`.
pub fn primary_start(g: &G, end: u32) -> u32 {
    let mut q = end - 1;
    loop {
        let t = g.tok(q);
        if matches!(t.kind(), k::RP | k::RB | k::RC | k::NTC) {
            q = open_of(g, q);
            let before = g.tok(q - 1);
            if before == k::BANG && g.tok(q - 2).kind() == k::MACID {
                q -= 2;
            } else if t.kind() == k::RC || !(ends_operand(before) || ends_arguments(g, q - 1)) {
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
        if !matches!(g.tok(q - 1), k::DOT | k::PATH)
            || !ends_operand(g.tok(q - 2)) && !matches!(g.tok(q - 2), k::GT | k::SHR)
        {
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
        let prefix = matches!(g.tok(before).kind(), k::MINUS | k::BANG | k::STAR | k::AND);
        if !prefix || ends_operand(g.tok(before - 1)) {
            return q;
        }
        q = before;
    }
}

/// The `[` of the index that `q` is in, or that it begins or ends.
#[cold]
pub fn bracket_around(g: &G, mut q: u32) -> Option<u32> {
    if g.tok(q + 1).kind() == k::LB && ends_operand(g.tok(q)) {
        return Some(q + 1);
    }
    for _ in 0..256 {
        match g.tok(q).kind() {
            k::LB => return Some(q),
            k::RB => return Some(open_of(g, q)),
            k::RP | k::RC | k::NTC => q = open_of(g, q),
            k::SEMI | k::LC | k::EOF => return None,
            _ => {}
        }
        q -= 1;
    }
    None
}

/// Where the left operand of the operator at `sign` begins.
#[cold]
pub fn left_operand(g: &G, sign: u32) -> u32 {
    let level = crate::fx::prec(g.tok(sign).kind());
    let mut start = operand_start(g, sign);
    loop {
        let before = g.tok(start - 1);
        let binds_more = before.kind() == before && crate::fx::prec(before) >= level && crate::fx::prec(before) != 0;
        if !binds_more || !ends_operand(g.tok(start - 2)) {
            return start;
        }
        start = operand_start(g, start - 1);
    }
}

/// The operand of a `-` or `!` that ends at `last`: `a.b()` of `!a.b()`.
#[cold]
pub fn sign_before(g: &G, last: u32) -> Option<u32> {
    let start = operand_start(g, last + 1);
    matches!(g.tok(start).kind(), k::BANG | k::MINUS).then_some(start + 1)
}

/// Where the right operand of an operator like `sign` begins that ends before `end`.
#[cold]
pub fn right_operand(g: &G, end: u32, sign: u32) -> u32 {
    let level = crate::fx::prec(sign.kind());
    let mut start = operand_start(g, end);
    loop {
        let before = g.tok(start - 1);
        let binds_more = before.kind() == before && crate::fx::prec(before) > level;
        if !binds_more || !ends_operand(g.tok(start - 2)) {
            return start;
        }
        start = operand_start(g, start - 1);
    }
}

/// The value that the block at `q` ends with, and so on within that. `q` if there is no block, or it has no value.
#[cold]
pub fn innermost_tail(g: &G, q: u32) -> u32 {
    let open = q + (g.tok(q) == kw(s::UNSAFE)) as u32;
    if g.tok(open).kind() != k::LC {
        return q;
    }
    let close = open + g.tok(open).payload();
    if matches!(g.tok(close - 1).kind(), k::SEMI | k::LC) {
        return q;
    }
    innermost_tail(g, crate::attr::expr_start(g, close, false))
}

/// The start of the binary operation, or the index, that has token `q` in its right operand or right behind that.
/// Where the operation begins whose last token is at `last`.
fn ended_operation(g: &G, last: u32) -> u32 {
    let mut right = operand_start(g, last + 1);
    while g.tok(right - 1) == kw(s::AS) {
        right = operand_start(g, right - 1);
    }
    let sign = g.tok(right - 1);
    let is_operator = sign.kind() == sign && crate::fx::prec(sign) != 0 || matches!(sign, k::MULEQ..=k::OREQ);
    if is_operator && ends_operand(g.tok(right - 2)) {
        binary_start(g, right)
    } else if g.tok(right).kind() == k::MINUS {
        right
    } else {
        operation_start(g, last)
    }
}
fn operation_start(g: &G, q: u32) -> u32 {
    // Which operator?
    let mut right = q;
    if !ends_operand(g.tok(q - 1)) || !matches!(g.tok(q).kind(), k::SEMI | k::COMMA | k::RP | k::RB | k::RC) {
        while crate::fx::prec(g.tok(right - 1).kind()) != 0 && !ends_operand(g.tok(right - 2)) {
            right -= 1;
        }
    } else {
        right = operand_start(g, q);
    }
    let sign = g.tok(right - 1);
    if sign.kind() == k::LB && ends_operand(g.tok(right - 2)) {
        return primary_start(g, right - 1);
    }
    let level = if sign.kind() == sign { crate::fx::prec(sign) } else { 0 };
    if level == 0 {
        // What a block ends with.
        if sign.kind() == k::SEMI && g.tok(q).kind() == k::RC {
            return operation_start(g, q + 1);
        }
        return if ends_operand(g.tok(q - 1)) && g.tok(q).kind() == k::RP {
            primary_start(g, q + 1)
        } else {
            right
        };
    }
    binary_start(g, right)
}
/// Where the operation of two operands begins whose right one begins at `right`.
fn binary_start(g: &G, right: u32) -> u32 {
    let sign = g.tok(right - 1);
    let level = crate::fx::prec(sign.kind());
    let mut left = operand_start(g, right - 1);
    while g.tok(left - 1) == kw(s::AS) {
        left = operand_start(g, left - 1);
    }
    if level == 0 {
        return left;
    }
    while ends_operand(g.tok(left - 2)) && (g.tok(left - 1) & !63) == 0 && crate::fx::prec(g.tok(left - 1)) >= level {
        left = operand_start(g, left - 1);
    }
    // `(a / b)` as a whole.
    let open = left - 1;
    let alone = g.tok(open).kind() == k::LP && !ends_operand(g.tok(open - 1)) && g.tok(open - 1).kind() != k::BANG;
    let close = open + g.tok(open).payload();
    if alone && operand_start(g, close) == right {
        open
    } else {
        left
    }
}

/// What is wrong with a call whose `)` is at `q` is wrong with one argument, or with what `f::<T>()` says that a
/// parameter is: that whose type has the bound with trait `tr`, or if that is `NONE` any bound. Else with the fn.
#[cold]
pub fn argument(g: &G, q: u32, tr: Option<Asks>) -> u32 {
    if q > 0 && g.tok(q - 1) == kw(s::FOR) {
        // The pattern of a loop stands for what it goes over.
        let word = unless_wrong(|| g.skip_alts(q)).unwrap_or(q);
        if g.tok(word) == kw(s::IN) {
            return word + 1;
        }
    }
    let is_behind = matches!(g.tok(q).kind(), k::SEMI | k::COMMA | k::RC) && g.tok(q - 1).kind() == k::RP;
    let mut q = if is_behind { q - 1 } else { q };
    // The last token of `&a`.
    if matches!(g.tok(q + 1).kind(), k::COMMA | k::RP) && !matches!(g.tok(q).kind(), k::RP | k::RB | k::RC) {
        let start = value_before(g, q + 1);
        if g.tok(start) == k::AND && matches!(g.tok(start - 1).kind(), k::LP | k::COMMA) {
            return start;
        }
    }
    // The parameters of a fn itself.
    if g.tok(q).kind() == k::LP && g.tok(generics_of(g, q) - 2) == kw(s::FN) {
        let result = g.behind_tree(q) + 1;
        let is_of_main =
            tr.is_some_and(|tr| trait_name(g, Some(tr)) != 0 && g.name(trait_name(g, Some(tr))) == "Termination");
        return if is_of_main && g.tok(result - 1) == k::ARROW {
            result
        } else {
            q
        };
    }
    // `<A as Trait>::B` as a type.
    if g.tok(q).kind() == k::IDENT && g.tok(q - 1) == k::PATH && matches!(g.tok(q - 2), k::GT | k::SHR) {
        let start = path_with_types(g, q);
        if g.tok(start) == k::LT && matches!(g.tok(start - 1), k::COLON | k::ARROW) {
            return start;
        }
    }
    if g.tok(q).kind() == k::LP && ends_operand(g.tok(q - 1)) {
        q += g.tok(q).payload();
    }
    let asks_size = tr.is_some_and(|tr| tr == g.lang_tr(La::TSIZED));
    if let Some(tr) = tr.filter(|_| g.tok(q + 1).kind() == k::LC) {
        // `S {`, `S::<u8> {`
        let name = if matches!(g.tok(q), k::GT | k::SHR) {
            open_angle(g, q) - 2
        } else {
            q
        };
        if g.tok(name).kind() == k::IDENT {
            let of_size = asks_size.then(|| value_behind_pointer(g, name)).flatten();
            return of_size.or_else(|| field_value(g, name, q + 1, tr)).unwrap_or(q);
        }
    }
    if asks_size && g.tok(q).kind() == k::IDENT {
        return value_behind_pointer(g, q).unwrap_or(q);
    }
    if g.tok(q).kind() != k::RP {
        return q;
    }
    let iterates = |tr: TraitId| g.name(g.traits[tr].name).ends_with("Iterator");
    if g.tok(q + 1).kind() == k::LC && tr.and_then(Asks::as_trait).is_some_and(iterates) {
        // `for _ in ..`
        return crate::attr::start_of(g, q + 1);
    }
    let open = open_of(g, q);
    let args = list(g, open + 1, q);
    let turbofish = matches!(g.tok(open - 1), k::GT | k::SHR);
    let angle = if turbofish { open_angle(g, open - 1) } else { open };
    let turbofish = turbofish && g.tok(angle - 1) == k::PATH;
    let name = if turbofish { angle - 2 } else { open - 1 };
    if g.tok(name).kind() != k::IDENT {
        return if args.len() == 1 { args[0] } else { named_type(g, open) };
    }
    if let Some(value) = asks_size.then(|| value_behind_pointer(g, name)).flatten() {
        return value;
    }
    let method = g.tok(name - 1) == k::DOT;
    let start = if method { name } else { path_start(g, name) };
    let called = crate::around::called_fn(g, open);
    if let Some(f) = called.or_else(|| the_fn(g, g.tok(name).payload())) {
        // `Trait::f(..)` or `Type::f(..)`: whether the type has the trait of the fn itself. That type is the first
        // parameter of the fn, so it is that of the argument that tells it.
        let is_of_trait = !method
            && f.home.as_trait().is_some_and(|of| Some(of.into()) == tr)
            && matches!(g.tok(start).kind(), k::IDENT | k::KW);
        let names_type = is_of_trait && name > start && g.tok(name - 2).payload() != trait_name(g, tr);
        if names_type {
            return start;
        }
        let param = if is_of_trait { Some(0) } else { bounded(g, f, tr) };
        if let Some(param) = param {
            let skip = (method && f.has_self) as usize;
            let with: Vec<usize> = (0..f.params.len() as usize)
                .filter(|i| g.mentions(g.list(f.params)[*i], &|p| p == param))
                .collect();
            let given = if turbofish {
                list(g, angle + 1, open - 1)
            } else {
                vec![]
            };
            let lifetimes = given.iter().filter(|q| g.tok(**q).kind() == k::LIFE).count();
            if let Some(of_fn) = (param as usize).checked_sub(f.nig as usize) {
                if let Some(ty) = given.get(lifetimes + of_fn) {
                    return *ty;
                }
            }
            match with[..] {
                // Only what the call gives is of the type: all of it is marked.
                [] if !method => return start,
                [] => {}
                // Of what a method is called on the name of the method is marked.
                [number] => return number.checked_sub(skip).map_or(name, |i| args.get(i).copied().unwrap_or(q)),
                _ => return start,
            }
        }
    }
    if let Some(value) = field_with_bound(g, name, tr).filter(|_| !method) {
        if let Some(argument) = args.get(value) {
            return *argument;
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

/// How much is marked at `start`, the place that `argument` found for a bound with trait `tr`, if that is a path that
/// is
/// called: the type before the name, or the path, or `None` for all of an expression.
#[cold]
pub fn extent_of_callee(g: &G, start: u32, tr: TraitId) -> Option<Extent> {
    let open = bracket_behind_path(g, start);
    let f = (g.tok(open).kind() == k::LP).then(|| crate::around::called_fn(g, open))??;
    if f.home.as_trait() == Some(tr) {
        let name = (start..open).rev().find(|q| g.tok(*q) == tok(k::IDENT, f.name))?;
        let is_type = name > start && g.tok(name - 2).payload() != g.traits[tr].name;
        if is_type {
            return Some(Extent::UpTo(name - 1));
        }
    }
    let is_of_trait = f.home.as_trait() == Some(tr);
    let param = if is_of_trait {
        0
    } else {
        bounded(g, f, Some(tr.into()))?
    };
    let params = g.list(f.params);
    let count = params.iter().filter(|ty| g.mentions(**ty, &|p| p == param)).count();
    (count > 1).then_some(Extent::Callee)
}

/// The token behind the path that begins at `start`, `a::b::<C>`: the `(` if that is called.
pub fn bracket_behind_path(g: &G, start: u32) -> u32 {
    let mut name = start;
    while g.tok(name + 1) == k::PATH && g.tok(name + 2).kind() == k::IDENT {
        name += 2;
    }
    if g.tok(name + 1) == k::PATH && g.tok(name + 2) == k::LT {
        g.skip_angles(name + 2)
    } else {
        name + 1
    }
}

/// The arguments of the call at `open` that are of the type that has to have trait `tr`.
#[cold]
pub fn arguments_with_bound(g: &G, open: u32, tr: TraitId) -> Vec<u32> {
    let Some(f) = crate::around::called_fn(g, open) else {
        return vec![];
    };
    let is_method = f.has_self && g.tok(open - 1).kind() == k::IDENT && g.tok(open - 2) == k::DOT;
    let params = g.list(f.params);
    let args = list(g, open + 1, open + g.tok(open).payload());
    let is_it = |ty: Ty| bounded(g, f, Some(tr.into())).is_some_and(|param| ty == Ty::param(param));
    let taken = params.iter().skip(is_method as usize).zip(args);
    taken.filter(|(ty, _)| is_it(**ty)).map(|(_, arg)| arg).collect()
}

/// Where the parts between `start` and `end` begin that commas separate.
pub fn list(g: &G, start: u32, end: u32) -> Vec<u32> {
    let (mut parts, mut p, mut depth) = (vec![], start, 0);
    while p < end {
        if parts.is_empty() || depth == 0 && g.tok(p - 1) == k::COMMA {
            parts.push(p);
        }
        match g.tok(p) {
            k::LT => depth += 1,
            k::GT => depth -= 1,
            k::SHR => depth -= 2,
            word if crate::mac::opens(word) => p += word.payload(),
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
    let mut found = g.own_fns().map(|i| &g.fns[i]).filter(|f| f.name == name);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The value of the field that says what the parameter with a bound of trait `tr` is, in the struct expression that has
/// its name at `q` and its fields at `open`. Only if there are not several.
fn field_value(g: &G, q: u32, open: u32, tr: Asks) -> Option<u32> {
    let (adt, fields) = fields_named(g, g.tok(q).payload())?;
    let param = bounded_in(g, g.bounds.slice(adt.b0 as usize, adt.nb as usize), tr.into())?;
    let mut with = g
        .fields
        .slice(fields.start as usize, fields.len())
        .iter()
        .filter(|f| g.mentions(f.ty, &|p| p == param));
    let field = with.next().filter(|_| with.next().is_none())?.name;
    value_of_field(g, open, field)
}

/// In `S(x)` or `S { a: x }`, with that name at `q`: the first value whose type has a parameter behind a pointer. It
/// tells what the struct is applied to, and that may have no size.
#[cold]
pub fn value_behind_pointer(g: &G, q: u32) -> Option<u32> {
    let open = q + 1;
    if g.tok(q).kind() != k::IDENT || !matches!(g.tok(open).kind(), k::LP | k::LC) {
        return None;
    }
    let (_, fields) = fields_named(g, g.tok(q).payload())?;
    let fields = g.fields.slice(fields.start as usize, fields.len());
    let is_behind = |field: &Field| g.hasp(field.ty) && !field.ty.is_param();
    let index = fields.iter().position(is_behind)?;
    if g.tok(open).kind() == k::LC {
        return value_of_field(g, open, fields[index].name);
    }
    list(g, open + 1, open + g.tok(open).payload()).get(index).copied()
}

/// The only struct or enum of this program with a struct or variant `name`, and its fields: from which one on, and how
/// many.
pub fn fields_named(g: &G, name: u32) -> Option<(&Adt, std::ops::Range<u32>)> {
    let own = g.own_adts().map(|i| &g.adts[i]);
    let mut found = own.filter_map(|adt| fields_by_name(g, adt, name).map(|fields| (adt, fields)));
    found.next().filter(|_| found.next().is_none())
}

/// The fields of struct `adt`, if that has this name, or of its variant that has it.
pub fn fields_by_name(g: &G, adt: &Adt, name: u32) -> Option<std::ops::Range<u32>> {
    if !adt.is_enum() {
        return (adt.name == name).then(|| adt.fields..adt.fields + adt.nfields);
    }
    let variants = g.variants.slice(adt.variants as usize, adt.nvariants as usize);
    let variant = variants.iter().find(|variant| variant.name == name)?;
    Some(variant.fields..variant.fields + variant.nfields)
}

/// What `field` is given in the braces at `open`.
pub fn value_of_field(g: &G, open: u32, field: u32) -> Option<u32> {
    let close = open + g.tok(open).payload();
    let at = list(g, open + 1, close)
        .into_iter()
        .find(|at| g.tok(*at).kind() == k::IDENT && g.tok(*at).payload() == field)?;
    Some(if g.tok(at + 1) == k::COLON { at + 2 } else { at })
}

/// The parameter of `f` that has a bound with trait `tr`, or if that is `NONE` one that says what an associated type
/// is. Only if there are not several.
fn bounded(g: &G, f: &Func, tr: Option<Asks>) -> Option<u32> {
    bounded_in(g, g.bounds.slice(f.b0 as usize, f.nb as usize), tr)
}

/// The same in a list of bounds.
fn bounded_in(g: &G, bounds: &[Bound], tr: Option<Asks>) -> Option<u32> {
    let mut param = None;
    for b in bounds {
        // `T: Trait<Assoc = ..>` where no trait is given.
        let (of, args) = match (tr, b.tr.get()) {
            (Some(tr), Asked::Trait(of)) if tr == of => (of, b.args),
            (None, Asked::Item(it)) if !b.args.is_local() => (g.trait_of(it), g.tuple_of(b.args)[0]),
            _ => continue,
        };
        let me = g.trargs(of, &args)[0];
        if let Tk::Param(i) = g.kind(me) {
            if param.is_some_and(|other| other != i) {
                return None;
            }
            param = Some(i);
        }
    }
    param
}

/// Which field of the struct or variant `name` has the type parameter that asks for `tr`.
fn field_with_bound(g: &G, name: u32, tr: Option<Asks>) -> Option<usize> {
    let (adt, fields) = fields_named(g, g.tok(name).payload())?;
    let param = bounded_in(g, g.bounds.slice(adt.b0 as usize, adt.nb as usize), tr)?;
    let fields = g.fields.slice(fields.start as usize, fields.len());
    fields.iter().position(|field| g.mentions(field.ty, &|p| p == param))
}

/// Where the value begins that ends before `end`, with the signs before it, as in `&mut a.b`.
pub fn value_before(g: &G, end: u32) -> u32 {
    let mut start = primary_start(g, end);
    loop {
        let sign = start - 1 - u32::from(g.tok(start - 1) == kw(s::MUT));
        if !matches!(g.tok(sign).kind(), k::AND | k::STAR | k::MINUS | k::BANG) || ends_operand(g.tok(sign - 1)) {
            return start;
        }
        start = sign;
    }
}

/// The name of `tr`, if that is a trait, as in a token.
fn trait_name(g: &G, tr: Option<Asks>) -> u32 {
    tr.and_then(Asks::as_trait).map_or(0, |tr| g.traits[tr].name)
}

/// `T` of `<T as Trait>::f(`, whose bracket is at `open`; else the `)` of that.
fn named_type(g: &G, open: u32) -> u32 {
    let start = primary_start(g, open);
    if g.tok(start) == k::LT {
        start + 1
    } else {
        open + g.tok(open).payload()
    }
}

/// The generic parameters of the fn whose `(` is at `sig`, or what is in their place.
#[cold]
pub fn generics_of(g: &G, sig: u32) -> u32 {
    let mut p = sig;
    while p > 2 && g.tok(p - 2) != kw(s::FN) {
        if matches!(g.tok(p).kind(), k::LC | k::RC | k::SEMI | k::EOF) {
            return sig;
        }
        p -= 1;
    }
    p
}

/// The type for which the impl is whose trait is named at `tok`.
#[cold]
pub fn self_type(g: &G, tok: u32) -> u32 {
    let mut q = tok;
    loop {
        match g.tok(q) {
            t if t == kw(s::FOR) && g.tok(q + 1) != k::LT => return q + 1,
            t if matches!(t.kind(), k::LC | k::SEMI | k::EOF) => return tok,
            t if matches!(t.kind(), k::LP | k::LB | k::NTO) => q += t.payload(),
            _ => {}
        }
        q += 1;
    }
}

/// The type of parameter `i` in the list whose `(` is at `sig`, or of the result behind it if there are not as many.
#[cold]
pub fn sig_type(g: &G, sig: u32, i: u32) -> u32 {
    let end = sig + g.tok(sig).payload();
    let (mut q, mut n, mut start, mut depth) = (sig + 1, 0, sig + 1, 0);
    let type_at = |start: u32, end: u32| (start..end).find(|q| g.tok(*q) == k::COLON).map_or(start, |q| q + 1);
    while q < end {
        match g.tok(q).kind() {
            k::LP | k::LB | k::LC | k::NTO => q += g.tok(q).payload(),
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

/// Is the place that begins with the name at `q` assigned to?
#[cold]
pub fn assigned(g: &G, q: u32) -> bool {
    let mut p = q + 1;
    loop {
        match g.tok(p).kind() {
            k::DOT => p += 2,
            k::LB => p += g.tok(p).payload() + 1,
            k::EQ | k::MULEQ..=k::OREQ => return true,
            _ => return false,
        }
    }
}

/// Is `at` the value of an arm, but the first, of a `match` whose type nothing asks for?
#[cold]
pub fn is_free_arm(g: &G, at: u32) -> bool {
    let block = g.tok(at - 1).kind() == k::LC && g.tok(at - 2).kind() == k::FATARROW;
    let mut p = if block { at - 2 } else { at - 1 };
    if g.tok(p).kind() != k::FATARROW {
        return false;
    }
    let mut others = false;
    while g.tok(p).kind() != k::LC {
        if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC | k::NTC) {
            p = open_of(g, p);
        }
        p -= 1;
        others |= g.tok(p).kind() == k::FATARROW;
        if p < 2 {
            return false;
        }
    }
    let words = head_words(g, p);
    let Some(back) = words.iter().position(|word| *word == kw(s::MATCH)) else {
        return false;
    };
    others && is_untyped(g, p - 1 - back as u32, at)
}

/// Is `at` in the last statement of an `else` whose `if` has a type that nothing asks for?
#[cold]
pub fn is_free_else(g: &G, at: u32) -> bool {
    let mut p = at;
    while g.tok(p).kind() != k::LC {
        match g.tok(p).kind() {
            k::EOF | k::LP | k::LB => return false,
            _ if p < 2 => return false,
            _ => p -= 1,
        }
        if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC | k::NTC) {
            p = open_of(g, p);
        }
    }
    let mut follows = false;
    // From the `{` of a branch to the `if` of the first one.
    loop {
        if g.tok(p - 1) == kw(s::ELSE) {
            if g.tok(p - 2).kind() != k::RC {
                return false;
            }
            p = open_of(g, p - 2);
            follows = true;
            continue;
        }
        let words = head_words(g, p);
        let Some(back) = words.iter().position(|word| *word == kw(s::IF)) else {
            return false;
        };
        let start = p - 1 - back as u32;
        if g.tok(start - 1) != kw(s::ELSE) {
            return follows && is_untyped(g, start, at);
        }
        p = start;
    }
}

/// Does nothing say which type the expression at `start` must have? It is a statement, or the value of a `let` without
/// a type.
fn is_untyped(g: &G, start: u32, end: u32) -> bool {
    let words = head_words(g, start);
    let is_statement = || {
        let open = start - 1;
        let around = g.own_fns().map(|i| &g.fns[i]).find(|f| f.body() == open);
        // Of `impl Trait` only the values tell what it is, the first `return` too.
        let says_no_type = around.is_some_and(|f| {
            let arrow = f.sig + g.tok(f.sig).payload() + 1;
            let is_opaque = || g.tok(arrow + 1) == kw(s::IMPL) && !(open..end).any(|q| g.tok(q) == kw(s::RETURN));
            g.tok(arrow) != k::ARROW || !f.asyn && is_opaque()
        });
        says_no_type || unless_wrong(|| g.skip_expr(start)).is_some_and(|end| g.tok(end) == k::SEMI)
    };
    match words.first() {
        None => g.tok(start - 1).kind() != k::LC || is_statement(),
        Some(&k::EQ) => words
            .iter()
            .position(|word| *word == kw(s::LET))
            .is_some_and(|n| !words[..n].contains(&k::COLON)),
        _ => false,
    }
}

/// The token of a bound with trait `name` in the head of the fn with its parameters at `sig`, if possible for `param`.
#[cold]
pub fn own_bound(g: &G, sig: u32, name: u32, param: &str) -> Option<u32> {
    let end = (sig..).find(|q| matches!(g.tok(*q).kind(), k::LC | k::SEMI | k::EOF))?;
    let start = generics_of(g, sig);
    let bounds: Vec<u32> = (start..end)
        .filter(|q| g.tok(*q).kind() == k::IDENT && g.tok(*q).payload() == name)
        .map(|q| path_start(g, q))
        .filter(|q| matches!(g.tok(*q - 1), k::COLON | k::PLUS))
        .collect();
    let of_param = |q: &u32| {
        let mut p = *q - 1;
        while p > start && g.tok(p) != k::COLON {
            p -= 1;
        }
        g.tok_text(g.tok(p - 1)) == param
    };
    bounds.iter().copied().find(of_param).or(bounds.first().copied())
}

/// Generic argument `index`, lifetimes not counted, of the first list of arguments in the path or type at `q`.
#[cold]
pub fn generic_argument(g: &G, mut q: u32, index: usize) -> Option<u32> {
    if g.tok(q) == k::LT {
        // `<A as Trait<..>>::B`
        q = end_of_type(g, q + 1);
        if g.tok(q) != kw(s::AS) {
            return None;
        }
    }
    // Whatever is there now: the first token of a type that is wrong is no longer the name.
    q += 1;
    while matches!(g.tok(q).kind(), k::IDENT | k::KW) || g.tok(q) == k::PATH {
        q += 1;
    }
    if g.tok(q) != k::LT {
        return None;
    }
    let given = list(g, q + 1, g.skip_angles(q) - 1);
    let mut given = given.into_iter().filter(|q| g.tok(*q).kind() != k::LIFE);
    given.nth(index)
}

/// The token behind the type at `q`. If that is wrong itself its first token is no longer there, but the others are.
#[cold]
pub fn end_of_type(g: &G, q: u32) -> u32 {
    let behind_name = || {
        let mut end = g.behind_tree(q);
        while g.tok(end) == k::PATH && g.tok(end + 1).kind() == k::IDENT {
            end += 2;
        }
        if g.tok(end) == k::LT {
            end = g.skip_angles(end);
        }
        end
    };
    let gone = odd::wrongs(g.tok(q));
    if gone != 0 {
        return q + gone;
    }
    unless_wrong(|| g.skip_ty(q)).unwrap_or_else(behind_name)
}

/// Where the value begins that an error has at `q`, which may be the `)` of `()`, or what is behind a `break`.
#[cold]
fn value_start(g: &G, q: u32) -> u32 {
    let is_unit = g.tok(q).kind() == k::RP && g.tok(q - 1).kind() == k::LP;
    let ends = matches!(g.tok(q), k::SEMI | k::COMMA) || g.tok(q).kind() == k::RC;
    if is_unit || ends && g.tok(q - 1) == kw(s::BREAK) {
        q - 1
    } else {
        q
    }
}

/// The first token of the item whose `{` is at `open`, behind its attributes.
#[cold]
pub fn head_of_block(g: &G, open: u32) -> Option<u32> {
    if g.tok(open).kind() != k::LC {
        return None;
    }
    let words = [kw(s::IMPL), kw(s::TRAIT)];
    let ends = |q: &u32| matches!(g.tok(*q).kind(), k::SEMI | k::RC | k::LC | k::EOF);
    let word = (1..open)
        .rev()
        .take_while(|q| !ends(q))
        .filter(|q| words.contains(&g.tok(*q)))
        .last()?;
    Some(crate::attr::head_of(g, word))
}

/// Where the path begins that ends with the name at `q`, with the types that it names: `A::<u8>::B`, `<T as U>::B`.
#[cold]
pub fn path_with_types(g: &G, mut q: u32) -> u32 {
    while g.tok(q - 1) == k::PATH {
        q = match g.tok(q - 2) {
            k::GT | k::SHR => {
                let open = open_angle(g, q - 2);
                if g.tok(open - 1) != k::PATH {
                    return open;
                }
                open - 2
            }
            word if matches!(word.kind(), k::IDENT | k::KW) => q - 2,
            _ => return q - 1,
        };
    }
    q
}

/// Where the type is written that the `impl` at `head` is for.
#[cold]
pub fn type_of_impl(g: &G, head: u32) -> u32 {
    let of_trait = trait_of_impl(g, head);
    let mut q = of_trait.unwrap_or(head + 1);
    if of_trait.is_some() {
        while g.tok(q) != kw(s::FOR) {
            q = if g.tok(q) == k::LT {
                g.skip_angles(q)
            } else {
                g.behind_tree(q)
            };
        }
        q + 1
    } else if g.tok(q) == k::LT {
        g.skip_angles(q)
    } else {
        q
    }
}

/// Where the trait of the `impl` at `head` is written.
#[cold]
pub fn trait_of_impl(g: &G, head: u32) -> Option<u32> {
    let mut q = head + 1;
    if g.tok(q) == k::LT {
        q = g.skip_angles(q);
    }
    let start = q;
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) && g.tok(q) != kw(s::WHERE) {
        if g.tok(q) == kw(s::FOR) && q != start {
            return Some(start);
        }
        q = if g.tok(q) == k::LT {
            g.skip_angles(q)
        } else {
            g.behind_tree(q)
        };
    }
    None
}

/// Where the type at `start` is: "paths" or "the type of variable bindings", or what else that is read as one.
#[cold]
pub fn kind_of_place(g: &G, start: u32) -> &'static str {
    let words = head_words(g, start);
    match words.first() {
        Some(&k::LT | &k::COMMA) => "paths",
        Some(&k::COLON) if words.contains(&kw(s::LET)) => "the type of variable bindings",
        Some(&k::COLON) if words.contains(&kw(s::CONST)) => "const types",
        Some(&k::COLON) if words.contains(&kw(s::STATIC)) => "static types",
        Some(&k::COLON) => "field types",
        Some(&k::EQ) if words.contains(&kw(s::TYPE)) => "type aliases",
        Some(word) if *word == kw(s::AS) => "cast expression types",
        Some(word) if *word == kw(s::FOR) => "impl headers",
        Some(word) if *word == kw(s::WHERE) => "bounds",
        _ => "paths",
    }
}

/// The word of the item whose braces are around `q`: `impl`, `trait`, `mod`, ..
#[cold]
pub fn item_around(g: &G, mut q: u32) -> Option<u32> {
    while q > 1 {
        q -= 1;
        match g.tok(q).kind() {
            k::RC | k::RP | k::RB | k::NTC => q = open_of(g, q),
            k::LC => {
                let words = head_words(g, q);
                let items = [s::IMPL, s::TRAIT, s::MOD, s::EXTERN, s::FN];
                return items.into_iter().find(|item| words.contains(&kw(*item)));
            }
            k::EOF => return None,
            _ => {}
        }
    }
    None
}

/// The pattern of the `let` without a type whose value has token `q`.
#[cold]
pub fn untyped_let(g: &G, q: u32) -> Option<u32> {
    let mut p = if g.tok(q).kind() == k::SEMI { q - 1 } else { q };
    let mut assigned = false;
    loop {
        match g.tok(p).kind() {
            k::SEMI | k::LC | k::EOF => return None,
            k::RP | k::RB | k::RC | k::NTC => p = open_of(g, p),
            k::EQ => assigned = true,
            k::COLON if assigned => return None,
            k::KW if g.tok(p) == kw(s::LET) => return assigned.then_some(p + 1),
            _ => {}
        }
        p = p.checked_sub(1)?;
    }
}
/// Is `q` between the `impl` and the `{` of an impl?
#[cold]
pub fn in_head_of_impl(g: &G, q: u32) -> bool {
    let begins = |q: u32| matches!(g.tok(q).kind(), k::LC | k::RC | k::SEMI);
    let Some(q) = (1..q).rev().find(|q| begins(*q) || g.tok(*q) == kw(s::IMPL)) else {
        return false;
    };
    // `fn f(a: impl T<Self>)` is another one.
    let of_type = matches!(g.tok(q - 1).kind(), k::COLON | k::LP | k::COMMA | k::LT | k::ARROW | k::EQ | k::AND);
    g.tok(q) == kw(s::IMPL) && !of_type
}
