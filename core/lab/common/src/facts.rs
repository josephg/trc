//! What a lab found out, as text, to be compared with what rustc says. Made on demand, never within the time.
//!
//! A fact is one line that begins with the piece of text that it is about. rustc's facts come from the oracle in the
//! same words. Nothing is said of text that a macro wrote; what was given to a macro counts.

use crate::code::{By, Checked, ClosureId, Proj};
use crate::token::{Mark, NO_MARK, Tok, end_of};
use crate::types::{Ty, TyKind, TypesOf};
use crate::world::{BodyId, FnId, Owner, World};
use std::collections::BTreeSet;

/// What Rust does to a value unseen, in the order in which it does it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Adjust {
    /// `*` of a reference or `Box`.
    Deref,
    /// `*Deref::deref(&x)`, or `*DerefMut::deref_mut(&mut x)`.
    Overloaded { mutable: bool },
    Ref,
    RefMut,
    RefTwoPhase,
    Unsize,
    FnPointer,
    ClosurePointer,
    /// `!` to any type.
    Never,
}

/// Which text an expression has. A parenthesis around it belongs to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span { pub first: Tok, pub last: Tok }

/// A lab writes here if it is asked for facts. `types` of a fact may be variables: they are read at the end.
#[derive(Default)]
pub struct Facts {
    /// Each expression that is written, with its type before adjustments. Not: names of functions that are called,
    /// blocks, statements, `loop`, `for`, `while`, conditions with `let` and `?`, which rustc rewrites first. More than
    /// rustc says does no harm.
    pub exprs: Vec<(Span, Ty, Vec<Adjust>)>,
    /// Each name that a pattern binds, parameters included: its token and the type of the variable.
    pub binds: Vec<(Tok, Ty)>,
    /// What a call goes to, method calls and overloaded operators and indexes included: all type arguments, with
    /// those of the impl or trait first. Not calls of function pointers. A closure is called by `Fn::call` or its kin.
    pub calls: Vec<(Span, FnId, Vec<Ty>)>,
    /// Closures by their number in the output, with their text. Kind and captures are read from the output.
    pub closures: Vec<(Span, ClosureId)>,
}

/// The line of an expression, for the labs and for rustc.
///
/// `&*x` of a shared reference `x` changes nothing, and whether rustc writes it depends on lifetimes, which no lab
/// has. So it is left out on both sides where the adjustments begin with it. For `&mut` it is a real reborrow.
pub fn expr_line<T: AsRef<str>>(at: &str, ty: &str, adjusts: &[T]) -> String {
    let mut adjusts: Vec<&str> = adjusts.iter().map(AsRef::as_ref).collect();
    if ty.starts_with('&') && !ty.starts_with("&mut ") && adjusts.starts_with(&["Deref", "Ref"]) { adjusts.drain(..2); }
    format!("{at} expr {ty} [{}]", adjusts.join(", "))
}

impl Facts {
    /// `mark` is where an expression in a macro's own text would come from: it is left out.
    fn span(world: &World, span: Span) -> Option<String> {
        let own = |mark: Mark| mark == NO_MARK;
        (own(span.first.mark) && own(span.last.mark) && span.first.at >= world.source.case_from)
            .then(|| world.source.span(&(span.first.at..end_of(span.last, &world.symbols))))
    }

    /// The facts as lines. Type parameters have their names: rustc numbers lifetimes too, so numbers would not do.
    pub fn lines(&self, world: &World, body: BodyId, checked: &Checked) -> BTreeSet<String> {
        let names: Vec<&str> = match world.body(body).owner {
            Owner::Fn(id) => {
                let generics = &world.func(id).generics;
                let named = generics.names.len() - generics.unnamed;
                generics.names.iter().enumerate().map(|(n, name)| match world.text(*name) {
                    _ if n >= named => "impl",
                    "trait" => "Self",
                    name => name,
                }).collect()
            }
            Owner::Const(_) => Vec::new(),
        };
        self.numbered(world, checked).into_iter().map(|line| {
            let mut parts = line.split('#');
            let mut out = parts.next().unwrap_or_default().to_string();
            for part in parts {
                let end = part.find(|c: char| !c.is_ascii_digit()).unwrap_or(part.len());
                out += part[..end].parse().ok().and_then(|n: usize| names.get(n).copied()).unwrap_or("#");
                out += &part[end..];
            }
            out
        }).collect()
    }

    fn numbered(&self, world: &World, checked: &Checked) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let Some(code) = &checked.code else { return out };
        let types = TypesOf { world, own: &code.types };
        let name = |id: ClosureId| {
            let span = self.closures.iter().find(|(_, closure)| *closure == id).and_then(|(span, _)| Self::span(world, *span));
            format!("closure@{}", span.unwrap_or_default())
        };
        let show = |ty: Ty| types.show(ty, &name);
        for (span, ty, adjusts) in &self.exprs {
            let Some(at) = Self::span(world, *span) else { continue };
            let adjusts: Vec<String> = adjusts.iter().map(|a| format!("{a:?}")).collect();
            out.insert(expr_line(&at, &show(*ty), &adjusts));
        }
        for (tok, ty) in &self.binds {
            let Some(at) = Self::span(world, Span { first: *tok, last: *tok }) else { continue };
            out.insert(format!("{at} bind {}", show(*ty)));
        }
        for (span, id, args) in &self.calls {
            let Some(at) = Self::span(world, *span) else { continue };
            let args = if args.is_empty() { String::new() } else { format!("<{}>", types.show_all(args, &name)) };
            out.insert(format!("{at} call {}{args}", world.fn_name(*id)));
        }
        for (span, id) in &self.closures {
            let Some(at) = Self::span(world, *span) else { continue };
            let Some(closure) = code.fns.get(id.index()) else {
                out.insert(format!("{at} closure that is not in the output"));
                continue;
            };
            let mut captures: Vec<String> = closure.captures.iter().map(|capture| {
                let place = code.places[capture.place.index()];
                let mut projs = &code.projs[place.from as usize..][..place.len as usize];
                // `&*v` of a shared reference `v` or `&v`: only lifetimes tell which one rustc takes, so both are `v`.
                if let (By::Ref, Some((Proj::Deref, way))) = (capture.by, projs.split_last()) && is_shared(types, code.locals[place.local.index()].ty, way) { projs = way }
                let mut text = code.locals[place.local.index()].name.map_or("?".into(), |name| world.text(name).to_string());
                for proj in projs {
                    text = match *proj {
                        Proj::Deref => format!("*{text}"),
                        Proj::Field { field, .. } => format!("({text}).{field}"),
                        _ => format!("({text})[..]"),
                    };
                }
                format!("{:?} {text}", capture.by)
            }).collect();
            captures.sort();
            let kind = closure.kind.map_or("without a kind".into(), |kind| format!("{kind:?}"));
            out.insert(format!("{at} closure {kind} [{}]", captures.join(", ")));
        }
        out
    }
}

/// Does this way from a local lead to a shared reference?
fn is_shared(types: TypesOf<'_>, mut ty: Ty, way: &[Proj]) -> bool {
    // The type arguments of the structs that were entered: a parameter in the type of a field is one of the last.
    let mut entered: Vec<Vec<Ty>> = Vec::new();
    let mut plain = |mut ty: Ty, enter: Option<Vec<Ty>>| {
        entered.extend(enter);
        while let TyKind::Param(n) = types.kind(ty) && let Some(args) = entered.pop() { ty = args[n as usize] }
        ty
    };
    for proj in way {
        let next = match (types.kind(ty), *proj) {
            (TyKind::Ref { to, .. }, Proj::Deref) => Some((to, None)),
            (TyKind::Adt(_, args), Proj::Deref) => types.list(args).first().map(|to| (*to, None)),
            (TyKind::Tuple(parts), Proj::Field { field, .. }) => types.list(parts).get(field as usize).map(|part| (*part, None)),
            (TyKind::Adt(adt, args), Proj::Field { variant, field }) => {
                let variant = types.world.adt(adt).variants.get(variant as usize);
                variant.and_then(|v| v.fields.get(field as usize)).map(|f| (f.ty, Some(types.list(args).to_vec())))
            }
            (TyKind::Array(of, _) | TyKind::Slice(of), _) => Some((of, None)),
            _ => None,
        };
        let Some((next, enter)) = next else { return false };
        ty = plain(next, enter);
    }
    matches!(types.kind(ty), TyKind::Ref { mutable: false, .. })
}
