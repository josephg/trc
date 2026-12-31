//! A constant may not lend out what could be changed: no `&mut` to a temporary, and no `&` to one with a cell in it.
use super::{place::Place, *};
use std::collections::HashSet;

const CELL_LENT: &str = "interior mutable shared borrows of temporaries that have their lifetime extended until the \
    end of the program are not allowed";

const MUT_LENT: &str =
    "mutable borrows of temporaries that have their lifetime extended until the end of the program are not allowed";

/// The `&` that begins the value of the constant whose name is before `tk`, if its value is a block that ends in that.
#[cold]
fn lent_at(g: &G, tk: u32) -> Option<u32> {
    let value = value_at(g, tk);
    if g.tok(value).kind() != k::LC {
        return None;
    }
    let at = crate::attr::start_of(g, value + g.tok(value).payload());
    (g.tok(at) == k::AND).then_some(at)
}
/// Behind the `=` of the constant whose name is before `tk`.
fn value_at(g: &G, tk: u32) -> u32 {
    let mut q = tk;
    while !matches!(g.tok(q).kind(), k::EQ | k::SEMI | k::EOF) {
        q += 1;
    }
    q + 1
}
/// Is `x` a type with a cell in it, whatever its parameters are?
fn has_cell(g: &G, x: Def) -> bool {
    if dk(x) != d::TYPE {
        return false;
    }
    let (Tk::Struct(a) | Tk::Enum(a)) = g.look(x.ty()) else {
        return false;
    };
    g.cells(match g.adts[a].np {
        0 => x.ty(),
        _ => {
            let args = g.args_within(a).into_iter().map(|arg| if arg == t::ERASED { arg } else { t::U8 });
            g.intern_app(a, &args.collect::<Vec<_>>())
        }
    })
}

/// `{ let mut a = Some(Cell::new(0)); a = None; &{a} }`: rustc goes by what `a` ever was, not by the value at the end.
#[cold]
pub(super) fn check_text(g: &G, c: &Konst) {
    let ty = c.ty.peek();
    let is_lent = mods(ty) != 0 && {
        let (kind, to) = g.deref(ty);
        kind == REF && g.cells(to)
    };
    if !is_lent {
        return;
    }
    let Some(at) = lent_at(g, c.tok) else { return };
    if g.tok(at + 1).kind() != k::LC || g.tok(at + 2).kind() != k::IDENT {
        return;
    }
    let var = g.tok(at + 2);
    // Does `Cell::new(..)` begin at `q`?
    let makes_cell = |q: u32| {
        g.tok(q).kind() == k::IDENT
            && g.tok(q + 1) == k::PATH
            && g.tok(q + 3).kind() == k::LP
            && has_cell(g, g.lookup(c.module, g.tok(q).payload(), 0))
    };
    let mut q = c.tok;
    while g.tok(q).kind() != k::LC {
        q += 1;
    }
    q += 1;
    while q < at {
        let mut end = q;
        while end < at && g.tok(end) != k::SEMI {
            end = g.behind_tree(end);
        }
        let name = q + (g.tok(q) == kw(s::LET)) as u32 + (g.tok(q + 1) == kw(s::MUT)) as u32;
        if g.tok(name) == var && (q..end).any(makes_cell) {
            fail(at, CELL_LENT);
        }
        q = end + 1;
    }
}

/// `= &mut [];` at `q`, the end of the type of a constant or static: it is not promoted as it would be anywhere else.
#[inline]
pub(super) fn check_empty(g: &G, kind: ConstKind, q: u32) {
    let is_empty_list = g.tok(q) == k::EQ
        && g.tok(q + 1) == k::AND
        && g.tok(q + 2) == kw(s::MUT)
        && g.tok(q + 3) == tok(k::LB, 1)
        && g.tok(q + 5) == k::SEMI;
    if is_empty_list && kind != ConstKind::StaticMut {
        fail(q + 1, MUT_LENT);
    }
}

/// Checks the value of type `ty` in object `o`, of a constant or static (`kind`) whose name is before `tk`. (Of `*const
/// T` nobody knows what was borrowed.)
#[cold]
#[inline(never)]
pub(super) fn check(g: &G, kind: ConstKind, ty: Ty, o: u32, tk: u32) {
    // The places to look at, and whether a `&` leads there.
    let mut todo = vec![(Place::whole(g, o, ty), false)];
    let mut seen = HashSet::new();
    while let Some((value, is_lent)) = todo.pop() {
        let ty = value.ty;
        if is_lent && value.holds().has(Holds::CELL) {
            fail(lent_at(g, tk).unwrap_or(tk), CELL_LENT);
        }
        if mods(ty) == 0 {
            parts(value, &mut |part| todo.push((part, false)));
            continue;
        }
        let (pointer, to) = g.deref(ty);
        let Some((x, at)) = value.address(0) else { continue };
        let target = g.ob(x as usize);
        if target.own.is_some() {
            continue;
        }
        // `&mut []` is one to nothing.
        let is_nothing = target.bytes.is_empty()
            && mods(to) == 0
            && to != t::UNIT
            && !matches!(g.itself(to), Some(Tk::Struct(_) | Tk::Tuple(..)));
        if kind != ConstKind::StaticMut && (pointer == MUTREF || pointer == MPTR) && !is_nothing {
            fail(tk, MUT_LENT);
        }
        if !seen.insert((x, at, to)) {
            continue;
        }
        let behind = Place { g, ob: target, at, ty: to };
        match g.kind(to) {
            Tk::Slice(el) if mods(to) == 0 && g.layout(el).size != 0 => {
                let n = value.word(g.pw, g.pw) as u32;
                todo.extend((0..n).map(|i| (behind.element(i, el), pointer == REF)));
            }
            _ if to != t::STR => todo.push((behind, pointer == REF)),
            _ => {}
        }
    }
}
/// The fields or elements of `value` in which there may be an address.
fn parts<'g>(value: Place<'g>, each: &mut dyn FnMut(Place<'g>)) {
    let (g, ty) = (value.g, value.ty);
    if ty.is_prim() || value.ob.relocs.is_empty() || g.is_union(ty) {
        return;
    }
    if let Some(Tk::Array(el, n)) = g.itself(ty) {
        let n = if g.layout(el).size == 0 {
            n.or_many().min(1)
        } else {
            n.known()
        };
        (0..n).for_each(|i| each(value.element(i, el)));
    } else {
        value.fields().for_each(each);
    }
}
