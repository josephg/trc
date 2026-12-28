//! What the checker found out, to be compared with what rustc says. Made on demand, never within the time.

use crate::code::{By, Checked, ClosureId, ClosureKind, Proj};
use crate::load::Said;
use crate::token::{end_of, Kind, Mark, Tok, NO_MARK};
use crate::types::{kind, Ty, TyKind, D};
use crate::world::{BodyId, FnId, World};
use rustc_hash::FxHashMap;
use traits::term::{Terms, K, T};

/// What Rust does to a value unseen, in the order in which it does it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Adjust {
    /// `*` of a reference or `Box`.
    Deref,
    /// `*Deref::deref(&x)`, or `*DerefMut::deref_mut(&mut x)`.
    Overloaded {
        mutable: bool,
    },
    Ref,
    RefMut,
    RefTwoPhase,
    RawPointer,
    Unsize,
    FnPointer,
    ClosurePointer,
    ConstPointer,
    UnsafePointer,
    /// `!` to any type.
    Never,
}
impl Adjust {
    fn letter(self) -> char {
        match self {
            Adjust::Deref => 'D',
            Adjust::Overloaded { mutable } => {
                if mutable {
                    'O'
                } else {
                    'o'
                }
            }
            Adjust::Ref => 'R',
            Adjust::RefMut => 'M',
            Adjust::RefTwoPhase => '2',
            Adjust::RawPointer => 'P',
            Adjust::Unsize => 'U',
            Adjust::FnPointer => 'F',
            Adjust::ClosurePointer => 'C',
            Adjust::ConstPointer => 'X',
            Adjust::UnsafePointer => 'u',
            Adjust::Never => 'N',
        }
    }
}

/// Which text an expression has. A parenthesis around it belongs to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub first: Tok,
    pub last: Tok,
}

/// The checker writes here if it is asked for facts. Types may be variables: they are resolved at the end.
#[derive(Default)]
pub struct Facts {
    pub exprs: Vec<(Span, Ty, Vec<Adjust>)>,
    pub binds: Vec<(Tok, Ty)>,
    /// Calls by name, methods, overloaded operators and indexes: with all type arguments.
    pub calls: Vec<(Span, FnId, Vec<Ty>)>,
    pub closures: Vec<(Span, ClosureId, D)>,
}

/// `&*x` of a shared reference changes nothing, and whether rustc writes it depends on lifetimes.
fn same_adjusts(shared: bool, ours: &str, theirs: &str) -> bool {
    let plain = |s: &str| {
        if shared {
            s.strip_prefix("DR").unwrap_or(s).to_string()
        } else {
            s.to_string()
        }
    };
    let theirs = if theirs == "-" { "" } else { theirs };
    plain(ours) == plain(theirs)
}

/// Lifetimes within `for`, and the marks of a function's kind that no body can see, count for nothing here.
fn plain(ts: &mut Terms, ty: Ty) -> Ty {
    let erased = ts.g.mk(K::Erased, &[]);
    ts.map_each(ty, &mut |ts, t| match ts.k(t) {
        K::Bound(..) | K::Static | K::Named(_) => Some(erased),
        _ => None,
    })
}

/// The first few things in which the checker and rustc differ.
pub fn differ(world: &World, body: BodyId, facts: &Facts, checked: &Checked, said: &Said) -> Vec<String> {
    let mut out = Vec::new();
    let mut ts = Terms::new(world.global());
    let show = |ts: &Terms, t: T| ts.show(t, &|d| world.w.name(d).into());
    let own = |mark: Mark| mark == NO_MARK;
    let place = |span: &Span| (span.first.at, end_of(span.last, &world.symbols));
    let text = |lo: u32, hi: u32| {
        let line = world.text[..lo as usize].matches('\n').count() + 1;
        let piece: String = world.text[lo as usize..hi as usize].chars().take(70).collect();
        format!("{line}: `{}`", piece.replace('\n', " "))
    };
    if !checked.errors.is_empty() {
        for e in checked.errors.iter().take(3) {
            out.push(format!("error E{:04} at {}", e.code, text(e.at, e.at + 30.min(world.text.len() as u32 - e.at))))
        }
        return out;
    }
    let mut exprs: FxHashMap<(u32, u32), Vec<(Ty, String)>> = FxHashMap::default();
    for (span, ty, adjusts) in &facts.exprs {
        if !own(span.first.mark) || !own(span.last.mark) {
            continue;
        }
        exprs
            .entry(place(span))
            .or_default()
            .push((plain(&mut ts, *ty), adjusts.iter().map(|a| a.letter()).collect()));
    }
    let mut calls: FxHashMap<(u32, u32), Vec<(FnId, Vec<Ty>)>> = FxHashMap::default();
    let mut by_start: FxHashMap<u32, Vec<Ty>> = FxHashMap::default();
    for (span, id, args) in &facts.calls {
        if !own(span.first.mark) {
            continue;
        }
        let args: Vec<Ty> = args.iter().map(|ty| plain(&mut ts, *ty)).collect();
        by_start.entry(span.first.at).or_default().push(ts.mk(K::FnDef(D(id.0)), &args));
        calls.entry(place(span)).or_default().push((*id, args));
    }
    for (lo, hi, ty, adjusts) in &said.exprs {
        let ty = plain(&mut ts, *ty);
        let shared = matches!(kind(&ts, ty), TyKind::Ref { mutable: false, .. });
        let ours = exprs.get(&(*lo, *hi));
        if ours.is_some_and(|all| all.iter().any(|(is, adj)| *is == ty && same_adjusts(shared, adj, adjusts))) {
            continue;
        }
        // The name of a function that is called is no expression here, but part of the call.
        if let K::FnDef(d) = ts.k(ty) {
            if by_start.get(lo).is_some_and(|all| all.contains(&ty)) {
                continue;
            }
            if let Some(f) = world.fns.get(&d)
                && matches!(f.container, crate::world::Container::Constructor(..))
                && ours.is_none()
            {
                continue;
            }
        }
        let what = ours.map_or("nothing".into(), |all| {
            all.iter()
                .map(|(ty, adj)| format!("{} [{adj}]", show(&ts, *ty)))
                .collect::<Vec<_>>()
                .join(" | ")
        });
        out.push(format!("expr {} is {} [{adjusts}], found {what}", text(*lo, *hi), show(&ts, ty)));
    }
    for (lo, hi, ty) in &said.binds {
        let ty = plain(&mut ts, *ty);
        let ours: Vec<Ty> = facts
            .binds
            .iter()
            .filter(|(tok, _)| own(tok.mark) && tok.at == *lo)
            .map(|b| b.1)
            .collect();
        if !ours.iter().any(|is| plain(&mut ts, *is) == ty) {
            out.push(format!(
                "bind {} is {}, found {}",
                text(*lo, *hi),
                show(&ts, ty),
                ours.first().map_or("nothing".into(), |t| show(&ts, *t))
            ))
        }
    }
    for (lo, hi, d, args) in &said.calls {
        let args: Vec<Ty> = args.iter().map(|ty| plain(&mut ts, *ty)).collect();
        let ours = calls.get(&(*lo, *hi));
        if ours.is_some_and(|all| all.iter().any(|(id, own)| id.0 == d.0 && *own == args)) {
            continue;
        }
        let name = |d: u32, args: &[Ty]| {
            format!("{}<{}>", world.w.name(D(d)), args.iter().map(|t| show(&ts, *t)).collect::<Vec<_>>().join(", "))
        };
        let what = ours.map_or("nothing".into(), |all| {
            all.iter().map(|(id, args)| name(id.0, args)).collect::<Vec<_>>().join(" | ")
        });
        out.push(format!("call {} is {}, found {what}", text(*lo, *hi), name(d.0, &args)));
    }
    let Some(code) = &checked.code else { return out };
    for (lo, hi, d, how, captures) in &said.closures {
        let Some((_, id, _)) = facts.closures.iter().find(|c| c.2 == *d) else {
            out.push(format!("closure {} is not there", text(*lo, *hi)));
            continue;
        };
        let f = &code.fns[id.index()];
        let kind_is = match f.kind {
            Some(ClosureKind::Fn) => "Fn",
            Some(ClosureKind::FnMut) => "FnMut",
            _ => "FnOnce",
        };
        if kind_is != &**how {
            out.push(format!("closure {} is {how}, found {kind_is}", text(*lo, *hi)))
        }
        let shared_behind = |local: usize, way: &[Proj]| -> bool {
            let mut ty = code.locals[local].ty;
            for proj in way {
                ty = match (kind(&ts, ty), proj) {
                    (TyKind::Ref { to, .. }, Proj::Deref) => to,
                    (TyKind::Tuple(_), Proj::Field { field, .. }) => ts.kid(ty, *field as usize),
                    _ => return true,
                }
            }
            matches!(kind(&ts, ty), TyKind::Ref { mutable: false, .. })
        };
        let mut ours: Vec<String> = f
            .captures
            .iter()
            .map(|c| {
                let place = code.places[c.place.index()];
                let mut projs = &code.projs[place.from as usize..][..place.len as usize];
                if let (By::Ref, Some((Proj::Deref, way))) = (c.by, projs.split_last())
                    && shared_behind(place.local.index(), way)
                {
                    projs = way
                }
                let way: String = projs
                    .iter()
                    .map(|p| match p {
                        Proj::Deref => ".*".to_string(),
                        Proj::Field { variant, field } => format!(".{variant}:{field}"),
                        _ => ".?".into(),
                    })
                    .collect();
                format!(
                    "{}{}{way}",
                    match c.by {
                        By::Ref => 'I',
                        By::Mut => 'M',
                        By::Move => 'v',
                    },
                    code.locals[place.local.index()].name.map_or("?", |n| world.text(n))
                )
            })
            .collect();
        // rustc: `Immutable`, `UniqueImmutable`, `Mutable`.
        let mut theirs: Vec<String> = captures
            .iter()
            .map(|c| {
                let c = c.replacen('U', "M", usize::from(c.starts_with('U')));
                if c.starts_with('I') && c.ends_with(".*") {
                    c.trim_end_matches(".*").to_string()
                } else {
                    c
                }
            })
            .collect();
        for c in &mut ours {
            if c.starts_with('I') && c.ends_with(".*") {
                *c = c.trim_end_matches(".*").to_string()
            }
        }
        ours.sort();
        theirs.sort();
        if ours != theirs {
            out.push(format!("closure {} takes {theirs:?}, found {ours:?}", text(*lo, *hi)))
        }
    }
    let _ = (body, Kind::End);
    out
}
