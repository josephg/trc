//! What rustc says (E0511) when a `simd_*` intrinsic is called with types that it is not for.
use crate::glob::{is_int, mods, t, Tk, Ty, CPTR, G, MPTR};

type Check = Result<(), String>;

/// What the lanes may be.
#[derive(Clone, Copy, PartialEq)]
enum Lanes {
    Numbers,
    Integers,
}
use Lanes::*;

/// Is intrinsic `name` for the type arguments `a`? All of them are known.
#[cold]
pub fn check(g: &G, name: &str, a: &[Ty]) -> Check {
    let Some(name) = name.strip_prefix("simd_") else {
        return Ok(());
    };
    let of = |i: usize| a.get(i).copied().ok_or(String::new());
    let r = match name {
        "add" | "sub" | "mul" | "div" | "rem" | "neg" => lanewise(g, of(0)?, Numbers),
        "shl" | "shr" | "funnel_shl" | "funnel_shr" | "and" | "or" | "xor" | "bswap" | "bitreverse" | "ctlz"
        | "cttz" | "ctpop" => lanewise(g, of(0)?, Integers),
        "saturating_add" | "saturating_sub" => saturating(g, of(0)?),
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => compare(g, of(0)?, of(1)?),
        "cast" | "as" => same_length(g, of(0)?, of(1)?),
        "extract" | "extract_dyn" => element(g, of(0)?, of(1)?, "return"),
        "insert" | "insert_dyn" => element(g, of(0)?, of(1)?, "inserted"),
        "shuffle" => shuffle(g, of(0)?, of(1)?, of(2)?),
        "bitmask" => bitmask(g, of(0)?, of(1)?),
        "select_bitmask" => select_bitmask(g, of(0)?, of(1)?),
        "select" => select(g, of(0)?, of(1)?),
        "gather" => pointers(g, of(0)?, of(1)?, of(2)?, false),
        "scatter" => pointers(g, of(0)?, of(1)?, of(2)?, true),
        "masked_load" => masked(g, of(0)?, of(1)?, of(2)?, false),
        "masked_store" => masked(g, of(0)?, of(1)?, of(2)?, true),
        "reduce_and" | "reduce_or" | "reduce_xor" => reduce(g, name, of(0)?, of(1)?, Integers),
        _ if name.starts_with("reduce_add")
            || name.starts_with("reduce_mul")
            || matches!(name, "reduce_min" | "reduce_max") =>
        {
            reduce(g, name, of(0)?, of(1)?, Numbers)
        }
        "reduce_all" | "reduce_any" => all_or_any(g, name, of(0)?),
        _ => Ok(()),
    };
    // Nothing is said of a declaration with fewer parameters: it has an error of its own.
    match r {
        Err(e) if !e.is_empty() => Err(format!("invalid monomorphization of `simd_{name}` intrinsic: {e}")),
        _ => Ok(()),
    }
}
/// Type and number of the lanes of `ty`, which is `role`.
fn vector(g: &G, ty: Ty, role: &str) -> Result<(Ty, u32), String> {
    let lanes = if mods(ty) == 0 { g.vector(ty) } else { None };
    lanes.ok_or_else(|| format!("expected SIMD {role} type, found non-SIMD `{}`", g.tyname(ty)))
}
fn lanewise(g: &G, ty: Ty, lanes: Lanes) -> Check {
    let (e, _) = vector(g, ty, "input")?;
    if lanes == Integers && !is_int(e) || mods(e) != 0 {
        return Err(format!("unsupported operation on `{}` with element `{}`", g.tyname(ty), g.tyname(e)));
    }
    Ok(())
}
fn saturating(g: &G, ty: Ty) -> Check {
    let (e, _) = vector(g, ty, "input")?;
    if !is_int(e) {
        return Err(format!(
            "expected element type `{}` of vector type `{}` to be a signed or unsigned integer type",
            g.tyname(e),
            g.tyname(ty)
        ));
    }
    Ok(())
}
fn same_length(g: &G, from: Ty, to: Ty) -> Check {
    let (n, m) = (vector(g, from, "input")?.1, vector(g, to, "return")?.1);
    if n != m {
        return Err(format!(
            "expected return type with length {n} (same as input type `{}`), found `{}` with length {m}",
            g.tyname(from),
            g.tyname(to)
        ));
    }
    Ok(())
}
fn compare(g: &G, from: Ty, to: Ty) -> Check {
    same_length(g, from, to)?;
    let (e, _) = vector(g, to, "return")?;
    if !is_int(e) {
        return Err(format!(
            "expected return type with integer elements, found `{}` with non-integer `{}`",
            g.tyname(to),
            g.tyname(e)
        ));
    }
    Ok(())
}
fn element(g: &G, of: Ty, ty: Ty, role: &str) -> Check {
    let (e, _) = vector(g, of, "input")?;
    if e != ty {
        return Err(format!(
            "expected {role} type `{}` (element of input `{}`), found `{}`",
            g.tyname(e),
            g.tyname(of),
            g.tyname(ty)
        ));
    }
    Ok(())
}
fn shuffle(g: &G, from: Ty, index: Ty, to: Ty) -> Check {
    let Some((_, n)) = vector(g, index, "index").ok().filter(|v| v.0 == t::U32) else {
        return Err(format!("simd_shuffle index must be a SIMD vector of `u32`, got `{}`", g.tyname(index)));
    };
    let (e, _) = vector(g, from, "input")?;
    let (o, m) = vector(g, to, "return")?;
    if n != m {
        return Err(format!("expected return type of length {n}, found `{}` with length {m}", g.tyname(to)));
    }
    if e != o {
        return Err(format!(
            "expected return element type `{}` (element of input `{}`), found `{}` with element type `{}`",
            g.tyname(e),
            g.tyname(from),
            g.tyname(to),
            g.tyname(o)
        ));
    }
    Ok(())
}
/// The two types that a mask of `n` bits may have, and if `ty` is one of them.
fn mask_types(g: &G, n: u32, ty: Ty) -> (bool, String) {
    let (bits, bytes) = (n.next_power_of_two().max(8), n.div_ceil(8));
    let number = [(8, t::U8), (16, t::U16), (32, t::U32), (64, t::U64), (128, t::U128)]
        .iter()
        .any(|x| x.0 == bits && x.1 == ty);
    let array = mods(ty) == 0 && matches!(g.itself(ty), Some(Tk::Array(t::U8, n)) if g.count(n) == bytes as u64);
    (number || array, format!("`u{bits}` or `[u8; {bytes}]`"))
}
fn bitmask(g: &G, from: Ty, to: Ty) -> Check {
    let (e, n) = vector(g, from, "input")?;
    if !is_int(e) {
        return Err(format!("expected mask element type to be an integer, found `{}`", g.tyname(e)));
    }
    let (good, expected) = mask_types(g, n, to);
    if !good {
        return Err(format!("cannot return `{}`, expected {expected}", g.tyname(to)));
    }
    Ok(())
}
fn select_bitmask(g: &G, mask: Ty, ty: Ty) -> Check {
    let (_, n) = vector(g, ty, "argument")?;
    let (good, expected) = mask_types(g, n, mask);
    if !good {
        return Err(format!("invalid bitmask `{}`, expected {expected}", g.tyname(mask)));
    }
    Ok(())
}
/// The number of the lanes of `mask`, which must be integers.
fn mask_lanes(g: &G, mask: Ty) -> Result<u32, String> {
    let (e, n) = vector(g, mask, "mask")?;
    if !is_int(e) {
        return Err(format!("expected mask element type to be an integer, found `{}`", g.tyname(e)));
    }
    Ok(n)
}
fn select(g: &G, mask: Ty, ty: Ty) -> Check {
    let (_, n) = vector(g, ty, "argument")?;
    let m = mask_lanes(g, mask)?;
    if n != m {
        return Err(format!("mismatched lengths: mask length `{m}` != other vector length `{n}`"));
    }
    Ok(())
}
/// Does `pointer`, as given or in the lanes of the vector `whole`, point to a lane `e` of `value`, and may that be
/// written?
fn points_to(g: &G, whole: Ty, pointer: Ty, value: Ty, e: Ty, written: bool) -> Check {
    let raw = mods(pointer) != 0 && {
        let (kind, to) = g.deref(pointer);
        to == e && (kind == MPTR || kind == CPTR && !written)
    };
    if raw {
        return Ok(());
    }
    let kind = if written { "*mut" } else { "*_" };
    Err(format!(
        "expected element type `{}` of second argument `{}` to be a pointer to the element type `{}` of the \
        first argument `{}`, found `{}` != `{kind} {}`",
        g.tyname(pointer),
        g.tyname(whole),
        g.tyname(e),
        g.tyname(value),
        g.tyname(pointer),
        g.tyname(e)
    ))
}
fn pointers(g: &G, value: Ty, to: Ty, mask: Ty, written: bool) -> Check {
    let (e, n) = vector(g, value, "first")?;
    let (p, m) = vector(g, to, "second")?;
    if n != m {
        return Err(format!(
            "expected second argument with length {n} (same as input type `{}`), found `{}` with length {m}",
            g.tyname(value),
            g.tyname(to)
        ));
    }
    let (_, k) = vector(g, mask, "third")?;
    if n != k {
        return Err(format!(
            "expected third argument with length {n} (same as input type `{}`), found `{}` with length {k}",
            g.tyname(value),
            g.tyname(mask)
        ));
    }
    points_to(g, to, p, value, e, written)?;
    mask_lanes(g, mask).map(|_| ())
}
fn masked(g: &G, mask: Ty, pointer: Ty, value: Ty, written: bool) -> Check {
    let (_, n) = vector(g, mask, "first")?;
    let (e, m) = vector(g, value, "third")?;
    if n != m {
        return Err(format!(
            "expected third argument with length {n} (same as input type `{}`), found `{}` with length {m}",
            g.tyname(mask),
            g.tyname(value)
        ));
    }
    points_to(g, pointer, pointer, value, e, written)?;
    mask_lanes(g, mask).map(|_| ())
}
fn reduce(g: &G, name: &str, from: Ty, to: Ty, lanes: Lanes) -> Check {
    let (e, _) = vector(g, from, "input")?;
    if lanes == Integers && !is_int(e) {
        return Err(unsupported_reduce(g, name, from, e, to));
    }
    element(g, from, to, "return")
}
fn all_or_any(g: &G, name: &str, from: Ty) -> Check {
    let (e, _) = vector(g, from, "input")?;
    if !is_int(e) {
        return Err(unsupported_reduce(g, name, from, e, t::BOOL));
    }
    Ok(())
}
fn unsupported_reduce(g: &G, name: &str, from: Ty, e: Ty, to: Ty) -> String {
    format!("unsupported simd_{name} from `{}` with element `{}` to `{}`", g.tyname(from), g.tyname(e), g.tyname(to))
}
