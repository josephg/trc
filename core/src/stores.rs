//! The lint `unused_assignments`, from the tokens of the program: a value that a variable is given and that nothing
//! reads. Only what is plain without a graph of the fn is told: a value is replaced in the same block before the name
//! occurs again, or the name does not occur again at all and no loop comes back. Every other occurrence of the name
//! counts as one that reads it.
use crate::{
    glob::G,
    lex::{k, kw, s},
    lint::{close, cut_out, hollow, l, regions},
};

/// A value goes into the variable.
struct Write {
    /// Where the warning belongs.
    at: u32,
    /// The name of the variable, or 0 where that is made.
    name: u32,
    /// Behind the value.
    end: u32,
    block: u32,
    /// Is all between it and the variable read once at most?
    once: bool,
    what: &'static str,
}

struct Block {
    open: u32,
    end: u32,
    once: bool,
    plain: bool,
}

pub fn read(g: &G) -> Vec<(u32, u8, String)> {
    let mut found = vec![];
    for (a, b) in regions(g, false) {
        // The braces around.
        let (mut around, mut q): (Vec<u32>, u32) = (vec![], a);
        while q < b {
            while around.last().is_some_and(|o| close(g, *o) <= q) {
                around.pop();
            }
            let t = g.tok(q);
            if t & 63 == k::GAP {
                q += t >> 6;
                continue;
            }
            if t == k::HASH {
                if let Some(e) = cut_out(g, q, around.last().map_or(b, |o| close(g, *o))) {
                    q = e.max(q + 1);
                    continue;
                }
            }
            if t & 63 == k::LC && hollow(g, q) {
                q = close(g, q) + 1;
                continue;
            }
            if matches!(t & 63, k::LP | k::LB | k::LC) {
                around.push(q);
            }
            if t == kw(s::MUT) && g.name_at(q + 1).is_some_and(|n| !n.starts_with('_')) {
                if let Some(o) = around.last() {
                    variable(g, q, *o, &mut found);
                }
            }
            q += 1;
        }
    }
    found
}

/// The variable `mut x` at `q`, in the group that opens at `around`: of a simple `let`, or a parameter of a fn.
fn variable(g: &G, q: u32, around: u32, found: &mut Vec<(u32, u8, String)>) {
    let n = g.tok(q + 1);
    let paren = g.tok(around) & 63 == k::LP;
    let (first, body) = if !paren && g.tok(q - 1) == kw(s::LET) && matches!(g.tok(q - 2) & 63, k::SEMI | k::LC | k::RC)
    {
        let end = value_end(g, q);
        let Some(eq) = value_of(g, q + 2, end) else { return };
        (Write { at: eq + 1, name: 0, end, block: around, once: true, what: "assigned" }, around)
    } else if paren && g.tok(q + 2) == k::COLON && matches!(g.tok(q - 1) & 63, k::LP | k::COMMA) {
        let Some(body) = body_of(g, around) else { return };
        (Write { at: q, name: 0, end: body + 1, block: body, once: true, what: "passed" }, body)
    } else {
        return;
    };
    let mut writes = vec![first];
    let mut seen = vec![];
    look(g, n, body, writes[0].end, &mut writes, &mut seen);
    // One that is never read has another lint.
    if seen.iter().all(|p| writes.iter().any(|w| w.name == *p)) {
        return;
    }
    let name = g.name(n >> 6);
    for w in &writes {
        if is_lost(g, w, body, &writes, &seen) {
            found.push((w.at, l::unused_assignments, format!("value {} to `{name}` is never read", w.what)));
        }
    }
}

/// Is what `w` gives read by nothing? `seen`: where the name occurs.
fn is_lost(g: &G, w: &Write, body: u32, writes: &[Write], seen: &[u32]) -> bool {
    let Some(next) = seen.iter().find(|p| **p >= w.end) else {
        return w.name != 0 && w.once;
    };
    let Some(other) = writes.iter().find(|x| x.name == *next) else {
        return false;
    };
    let uses_it = seen.iter().any(|p| *p > other.name && *p < other.end);
    let leaves = |q: u32| matches!(g.tok(q), t if t == kw(s::BREAK) || t == kw(s::CONTINUE));
    !uses_it && other.block == w.block && (w.block == body || !(w.end..other.end).any(leaves))
}

/// Finds in the block that opens at `body`, from `from` on, where the name `n` occurs, and what is written to it.
fn look(g: &G, n: u32, body: u32, from: u32, writes: &mut Vec<Write>, seen: &mut Vec<u32>) {
    let mut blocks = vec![Block { open: body, end: close(g, body), once: true, plain: true }];
    let text = format!("{{{}", g.name(n >> 6));
    let mut q = from;
    while q < blocks[0].end {
        while blocks.last().unwrap().end <= q {
            blocks.pop();
        }
        let t = g.tok(q);
        let x = blocks.last().unwrap();
        if t & 63 == k::GAP {
            q += t >> 6;
            continue;
        }
        // What is cut out may be there for another target.
        let cut = if t == k::HASH {
            cut_out(g, q, x.end)
        } else if t & 63 == k::LC && hollow(g, q) {
            Some(close(g, q) + 1)
        } else {
            None
        };
        if let Some(e) = cut {
            let e = e.max(q + 1);
            if (q..e).any(|q| g.tok(q) == n) {
                seen.push(q);
            }
            q = e;
            continue;
        }
        if matches!(t & 63, k::LP | k::LB | k::LC) {
            let (once, plain) = if t & 63 == k::LC {
                kind(g, q)
            } else {
                (true, x.plain && g.tok(q - 1) != k::BANG)
            };
            let y = Block { open: q, end: close(g, q), once: once && x.once, plain: plain && x.plain };
            blocks.push(y);
        } else if t == n {
            seen.push(q);
            let begins = matches!(g.tok(q - 1) & 63, k::SEMI | k::LC | k::RC);
            if begins && g.tok(q + 1) == k::EQ && x.plain && g.tok(x.open) & 63 == k::LC {
                writes.push(Write {
                    at: q,
                    name: q,
                    end: value_end(g, q),
                    block: x.open,
                    once: x.once,
                    what: "assigned",
                });
            }
        } else if t & 63 == k::STR && g.lit_str(q).contains(&text) {
            seen.push(q);
        }
        q += 1;
    }
}

/// Of the braces at `q`: are they read at most once each time that what is around them is? And are they a block of this
/// fn?
fn kind(g: &G, q: u32) -> (bool, bool) {
    if g.tok(q - 1) == k::BANG {
        return (false, false);
    }
    let mut p = q - 1;
    let mut once = true;
    loop {
        let t = g.tok(p);
        match t & 63 {
            k::SEMI | k::LC | k::RC | k::COMMA | k::FATARROW | k::EOF | k::GAP | k::LP | k::LB => return (once, true),
            k::RP | k::RB => p = crate::lint::open(g, p),
            k::OR | k::OROR => once = false,
            k::KW if matches!(t >> 6, s::LOOP | s::WHILE | s::FOR) => once = false,
            k::KW if matches!(t >> 6, s::ASYNC | s::FN | s::MOVE | s::CONST | s::STATIC) => return (false, false),
            k::KW if matches!(t >> 6, s::MACRO | s::IMPL | s::TRAIT | s::MOD) => return (false, false),
            _ => {}
        }
        p -= 1;
    }
}

/// Behind the statement that has the token `q`: at its `;`, or where the block ends.
fn value_end(g: &G, mut q: u32) -> u32 {
    while !matches!(g.tok(q) & 63, k::SEMI | k::RC | k::EOF) {
        q = if matches!(g.tok(q) & 63, k::LP | k::LB | k::LC) {
            close(g, q)
        } else {
            q
        } + 1;
    }
    q
}
/// The `=` of a `let` with nothing but a name and a type before it.
fn value_of(g: &G, mut q: u32, end: u32) -> Option<u32> {
    if g.tok(q) != k::EQ && g.tok(q) != k::COLON {
        return None;
    }
    while q < end {
        if g.tok(q) == k::EQ {
            return Some(q);
        }
        q = if matches!(g.tok(q) & 63, k::LP | k::LB) {
            close(g, q)
        } else {
            q
        } + 1;
    }
    None
}
/// The body of the fn whose parameters begin at `at`.
fn body_of(g: &G, at: u32) -> Option<u32> {
    let mut f = at - 1;
    while !matches!(g.tok(f) & 63, k::KW | k::SEMI | k::LC | k::RC | k::EOF | k::GAP) {
        f -= 1;
    }
    if g.tok(f) != kw(s::FN) || g.tok(f - 1) == kw(s::ASYNC) {
        return None;
    }
    let e = value_end_or_body(g, close(g, at));
    (g.tok(e) & 63 == k::LC).then_some(e)
}
fn value_end_or_body(g: &G, mut q: u32) -> u32 {
    while !matches!(g.tok(q) & 63, k::SEMI | k::LC | k::EOF) {
        q += 1;
    }
    q
}
