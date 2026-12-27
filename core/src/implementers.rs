//! Which types implement a trait: what rustc shows below the error that one does not. The choice, the
//! order and the words are those of rustc's `report_similar_impl_candidates` (MIT or Apache-2.0). Only for errors.
use crate::attr;
use crate::fail::{Labelled, Remark, Unmet};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::wording::{replace_params, PARAM};

/// Of so many impls each is shown where it is.
const SHOWN: usize = 4;
/// So many types are listed, and of more all but the last of these.
const LISTED: usize = 9;

/// So many tokens the head of an impl has at most before its trait.
const MOST: u32 = 1000;

/// How much the type of an impl is like the one that should implement the trait, but for references.
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Likeness {
    Same,
    SameSort,
    Other,
}

/// An impl of the trait.
#[derive(PartialEq)]
struct Implementer {
    likeness: Likeness,
    /// The number of elements if it is an array.
    length: u64,
    me: String,
    /// `Trait<A>`
    of: String,
    /// The first token.
    head: u32,
}

/// Which types implement the trait instead.
#[cold]
pub fn remark(g: &G, unmet: &Unmet) -> Option<Remark> {
    let of = &g.traits[unmet.tr as usize];
    if of.tok == 0 || of.auto || of.spec & 3 == 3 {
        return None;
    }
    if unmet.name.contains(PARAM) || unmet.args.iter().any(|arg| arg.contains(PARAM)) {
        return None;
    }
    let ids: Vec<usize> = g
        .all(&g.timpls)
        .filter(|i| g.timpls[*i].tr == unmet.tr && !g.timpls[*i].neg)
        .collect();
    if ids.is_empty() {
        let text = "this trait has no implementations, consider adding one".into();
        let mut head = of.tok;
        while g.tok(head) != kw(s::TRAIT) {
            head -= 1;
        }
        let place = Labelled { tok: attr::head_of(g, head), extent: Extent::Definition, label: String::new() };
        return Some(Remark { level: "help", text, places: vec![place], ..Remark::default() });
    }
    let wanted = Kind::of(g, unmet)?;
    let mut all: Vec<Implementer> = ids
        .iter()
        .filter_map(|i| guard(|| implementer(g, &g.timpls[*i], &wanted)).ok()?)
        .collect();
    let nearest = all.iter().map(|x| x.likeness).min()?;
    all.retain(|x| x.likeness == nearest);
    if nearest == Likeness::Other && is_well_known(g, of) {
        return None;
    }
    if nearest == Likeness::Other {
        all.iter_mut().for_each(|x| x.length = 0);
    }
    // What a macro of the library has made cannot be shown.
    let is_made = |x: &Implementer| !g.own(x.head) && g.srcpos(x.head) != x.head;
    if all.len() <= SHOWN && all.iter().any(is_made) {
        return None;
    }
    all.sort_by_cached_key(|x| (x.length, format!("<{} as {}>", x.me, x.of)));
    let is_reference = unmet.name.starts_with('&');
    if all.len() == 1 && nearest == Likeness::Same && is_reference {
        // What is meant is the type behind the reference.
        return None;
    }
    let of_wanted = format!("{}{}", g.name(of.name), crate::wording::listed(&unmet.args));
    if all.iter().any(|x| x.of == of_wanted) {
        all.retain(|x| x.of == of_wanted);
    }
    match all.len() {
        0 => None,
        1 => Some(of_one(&all[0])),
        _ => Some(of_several(g, unmet.tr, &all)),
    }
}

fn of_one(one: &Implementer) -> Remark {
    let pointer = if one.me.starts_with("fn(") { "fn pointer " } else { "" };
    Remark {
        level: "help",
        text: format!("the trait `{}` is implemented for {pointer}`{}`", one.of, one.me),
        places: vec![Labelled { tok: one.head, extent: Extent::Definition, label: String::new() }],
        ..Remark::default()
    }
}

fn of_several(g: &G, tr: u32, all: &[Implementer]) -> Remark {
    let is_same = |name: fn(&Implementer) -> &str| all.iter().all(|x| name(x) == name(&all[0]));
    let (same_trait, same_type) = (is_same(|x| &x.of), is_same(|x| &x.me));
    let whole = whole_trait(g, tr);
    let mut text = if same_type {
        format!("`{}` implements trait `{whole}`", all[0].me)
    } else {
        format!("the following other types implement trait `{whole}`")
    };
    let told = |x: &Implementer, quote: &str| {
        if same_trait {
            format!("{quote}{}{quote}", x.me)
        } else if same_type {
            format!("{quote}{}{quote}", x.of)
        } else {
            format!("`{}` implements `{}`", x.me, x.of)
        }
    };
    if all.len() <= SHOWN {
        let place = |x: &Implementer| Labelled { tok: x.head, extent: Extent::Definition, label: told(x, "`") };
        // rustc shows the files in the order in which it has read them: that of the trait comes first.
        let file_of = |tok: u32| g.cut(tok).map(|cut| cut.file.s);
        let of_trait = file_of(g.traits[tr as usize].tok);
        let mut places: Vec<Labelled> = all.iter().map(place).collect();
        places.sort_by_key(|place| file_of(place.tok) != of_trait);
        return Remark { level: "help", text, places, all_primary: true, ..Remark::default() };
    }
    text.push(':');
    let shown = if all.len() <= LISTED { all.len() } else { LISTED - 1 };
    for x in &all[..shown] {
        text += &format!("\n  {}", told(x, ""));
    }
    if shown < all.len() {
        text += &format!("\nand {} others", all.len() - shown);
    }
    Remark { level: "help", text, ..Remark::default() }
}

/// The trait with the names of its own parameters.
fn whole_trait(g: &G, tr: u32) -> String {
    let of = &g.traits[tr as usize];
    let list = if of.gt != 0 { of.gt } else { of.lt } & !GC;
    let mut names = vec![];
    if list != 0 {
        for q in crate::spans::list(g, list + 1, g.skip_angles(list) - 1) {
            let q = if g.tok(q) == kw(s::CONST) { q + 1 } else { q };
            names.push(g.tok_text(g.tok(q)));
        }
    }
    format!("{}{}", g.name(of.name), crate::wording::listed(&names))
}

/// The names of the type and constant parameters of the `impl` at `head`.
fn params_of_impl(g: &G, head: u32) -> Vec<String> {
    if g.tok(head + 1) != k::LT {
        return vec![];
    }
    let params = crate::spans::list(g, head + 2, g.skip_angles(head + 1) - 1);
    let is_const = |q: u32| (g.tok(q) == kw(s::CONST)) as u32;
    let names = params.into_iter().map(|q| q + is_const(q));
    names
        .filter(|q| g.tok(*q).kind() == k::IDENT)
        .map(|q| g.tok_text(g.tok(q)).to_string())
        .collect()
}

/// Does rustc know trait `of` of its library by a name of its own? Then it is one that everybody knows.
fn is_well_known(g: &G, of: &Trait) -> bool {
    let word = (1..of.tok).rev().find(|q| g.tok(*q) == kw(s::TRAIT));
    let has = |name: &str| word.is_some_and(|word| attr::attr_of(g, word, name) != attr::head_of(g, word));
    !g.own(of.tok) && (has("lang") || has("rustc_diagnostic_item"))
}

fn implementer(g: &G, im: &TImpl, wanted: &Kind) -> Option<Implementer> {
    let args = g.trargs(im.tr, &im.args).to_vec();
    let me = args[0];
    let kind = Kind { ty: me, of: Sort::of(g, me) };
    if kind.of == Sort::Param || g.not_recommended(im) {
        return None;
    }
    let likeness = wanted.likeness(g, &kind);
    // A type that this program cannot name is not mentioned, but where it is like the one that is asked for.
    if likeness == Likeness::Other {
        let behind = kind.behind_pointers(g).0;
        if let Some(adt) = g.adt(behind).filter(|adt| !g.own(adt.tok)) {
            crate::importable::visible_path(g, mkdef(d::TYPE, adt.ty), adt.name)?;
        }
    }
    // One that a `derive` has made has none.
    let head = (im.tok.saturating_sub(MOST)..=im.tok)
        .rev()
        .find(|q| g.tok(*q) == kw(s::IMPL))?;
    let params = params_of_impl(g, head);
    let named = |ty: Ty| {
        let name = crate::typenames::telling(|| g.tyname(ty));
        replace_params(&name, |i| params.get(i).cloned().unwrap_or_else(|| "impl Trait".into()))
    };
    let ty = crate::spans::self_type(g, im.tok);
    let behind = g.skip_ty(ty);
    let has_lifetimes = (ty..behind).any(|q| g.tok(q).kind() == k::LIFE);
    // rustc compares like types without their lifetimes, and names others as they are written.
    let name = if has_lifetimes && likeness == Likeness::Other {
        crate::requires::as_written(g, ty, behind)
    } else {
        named(me)
    };
    let others: Vec<String> = g.written_args(im.tr, me, &args[1..]).iter().map(|arg| named(*arg)).collect();
    let length = match name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
        .and_then(|x| x.rsplit_once("; "))
    {
        Some((_, count)) => count.parse().unwrap_or(u64::MAX),
        None => 0,
    };
    let of = format!("{}{}", g.name(g.traits[im.tr as usize].name), crate::wording::listed(&others));
    Some(Implementer { likeness, length, me: name, of, head: attr::head_of(g, head) })
}

/// A type as rustc compares it with others.
struct Kind {
    /// `NONE` if it is not known.
    ty: Ty,
    of: Sort,
}

#[derive(PartialEq, Clone, Copy)]
enum Sort {
    Bool,
    Char,
    Text,
    Number,
    Pointer,
    List,
    Fn,
    Dyn,
    Closure,
    Tuple,
    Param,
    Projection,
    Never,
    Adt(u32),
}

impl Sort {
    fn of(g: &G, ty: Ty) -> Sort {
        if mods(ty) != 0 {
            return Sort::Pointer;
        }
        match g.tys[ty as usize] {
            Tk::Prim => match ty {
                t::BOOL => Sort::Bool,
                t::CHAR => Sort::Char,
                t::STR => Sort::Text,
                t::NEVER => Sort::Never,
                t::UNIT => Sort::Tuple,
                _ => Sort::Number,
            },
            Tk::Struct(adt) | Tk::Enum(adt) | Tk::App(adt, ..) => {
                if g.name(g.adts[adt as usize].name) == "String" && adt < g.base.adts {
                    Sort::Text
                } else {
                    Sort::Adt(adt)
                }
            }
            Tk::Tuple(..) => Sort::Tuple,
            Tk::Array(..) | Tk::Slice(_) => Sort::List,
            Tk::Ptr(_) => Sort::Pointer,
            Tk::Param(_) | Tk::Val(..) => Sort::Param,
            Tk::Proj(..) => Sort::Projection,
            Tk::FnDef(..) | Tk::FnPtr(..) => Sort::Fn,
            Tk::Closure(..) => Sort::Closure,
            Tk::Dyn(..) => Sort::Dyn,
        }
    }
}

impl Kind {
    /// That of the type which should implement the trait. None if too little is known of it.
    fn of(g: &G, unmet: &Unmet) -> Option<Kind> {
        if let Some(ty) = unmet.me {
            return Some(Kind { ty, of: Sort::of(g, ty) });
        }
        let of = match unmet.name.as_str() {
            "{integer}" | "{float}" => Sort::Number,
            _ => return None,
        };
        Some(Kind { ty: NONE, of })
    }
    fn likeness(&self, g: &G, other: &Kind) -> Likeness {
        let ((a, sort), (b, other_sort)) = (self.behind_pointers(g), other.behind_pointers(g));
        if sort == Sort::Param || other_sort == Sort::Param {
            Likeness::Other
        } else if a != NONE && a == b {
            Likeness::Same
        } else if sort == other_sort {
            Likeness::SameSort
        } else {
            Likeness::Other
        }
    }
    fn behind_pointers(&self, g: &G) -> (Ty, Sort) {
        let mut ty = self.ty;
        while ty != NONE {
            ty = match g.tys[(ty & BASE) as usize] {
                Tk::Ptr(of) => of,
                _ if mods(ty) != 0 => ty & BASE,
                _ => return (ty, Sort::of(g, ty)),
            }
        }
        (NONE, self.of)
    }
}
