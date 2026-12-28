//! What was meant by a method, field or variant that a type does not have: rustc proposes one with a similar name, or
//! says which ones there are. The words are only made when an error is certain and the body is read once
//! more for it; see recover.rs and lenient.rs.
use super::*;
use crate::distance::{best_match, best_match_with_parts, distance_with_parts};
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark};
use crate::marks::Extent;
use crate::similar::{note, replaced};
use std::collections::HashMap;

/// Fns and constants of impls and traits, sorted by name.
pub type Members = Vec<Member>;

/// A fn or constant with its name.
#[derive(Clone, Copy)]
pub struct Member {
    pub name: u32,
    pub def: Def,
}

/// So many types are looked through behind `Deref`.
const MOST_STEPS: usize = 8;

/// So many fields within fields are looked at.
const MOST_WITHIN: usize = 4;

pub(super) fn members(g: &G) -> &Members {
    g.lenient.members.get_or_init(|| {
        let of_type = |self_ty: Ty, home: HomeBits| match home.get() {
            Home::Own => self_ty != Ty::NONE,
            Home::Trait(_) => true,
            Home::Impl(_) => false,
        };
        let fns = g.all(&g.fns).filter(|i| of_type(g.fns[*i].self_ty, g.fns[*i].home));
        let consts = g.all(&g.consts).filter(|i| of_type(g.consts[*i].self_ty, g.consts[*i].home));
        let mut all: Members = fns.map(|i| Member { name: g.fns[i].name, def: i.def() }).collect();
        all.extend(consts.map(|i| Member { name: g.consts[i].name, def: i.def() }));
        all.sort_by_key(|x| (g.name(x.name), x.def));
        all
    })
}

/// A method that is often looked for under another name, as the library says.
pub struct Other {
    pub def: Def,
    /// By `#[rustc_confusables(..)]`, not by `#[doc(alias = ..)]`.
    pub is_confusable: bool,
}

/// The fns of `members` by such names.
pub type OtherNames = HashMap<String, Vec<Other>>;

pub(super) fn other_names(g: &G) -> &OtherNames {
    g.lenient.other_names.get_or_init(|| {
        let mut all = OtherNames::new();
        for def in members(g).iter().map(|x| x.def).filter(|def| dk(*def) == d::FN) {
            let Some(word) = g.fn_word(&g.fns[FnId::of(def)]) else {
                continue;
            };
            let mut before = g.back(crate::attr::head_of(g, word));
            while let Some((open, end)) = before.attribute() {
                let is = |q: u32, name: &str| g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()) == name;
                let is_confusable = is(open + 1, "rustc_confusables");
                if !is_confusable && !(is(open + 1, "doc") && (open..end).any(|q| is(q, "alias"))) {
                    continue;
                }
                for q in (open..end).filter(|q| g.tok(*q).kind() == k::STR) {
                    let name = crate::lex::str_bytes(g.lit(g.tok(q).payload()), 0);
                    let name = String::from_utf8_lossy(&name).to_string();
                    all.entry(name).or_default().push(Other { def, is_confusable });
                }
            }
        }
        all
    })
}

/// How many arguments the call has whose callee ends with the name at `tok`. None if that is not called.
pub(super) fn arguments(g: &G, tok: u32) -> Option<usize> {
    let mut open = tok + 1;
    if g.tok(open) == k::PATH && g.tok(open + 1) == k::LT {
        open = g.skip_angles(open + 1);
    }
    (g.tok(open).kind() == k::LP).then(|| crate::recover::list(g, open + 1, open + g.tok(open).payload()).len())
}

/// ``available fields are: `a`, `b` ``
fn available(names: &[&str]) -> String {
    let limit = if names.len() == 6 { 6 } else { 5 };
    let shown: Vec<String> = names.iter().take(limit).map(|name| format!("`{name}`")).collect();
    let more = if names.len() > limit {
        format!(" ... and {} others", names.len() - limit)
    } else {
        String::new()
    };
    format!("{}{more}", shown.join(", "))
}

fn is_number(name: &str) -> bool {
    name.bytes().all(|c| c.is_ascii_digit())
}

/// The field that is most like `name`.
fn field_like<'a>(names: &[&'a str], name: &str) -> Option<&'a str> {
    best_match(names, name, None).filter(|best| !(is_number(name) && is_number(best)))
}

impl Fx<'_> {
    /// Is an error certain, so that this go is only for what is said of it?
    pub(super) fn explains(&self) -> bool {
        self.telling || self.g.lenient.on
    }
    /// The type of `e` and those that it leads to with `*`.
    pub(super) fn steps(&mut self, mut e: E) -> Vec<Ty> {
        let mut all = vec![];
        while all.len() < MOST_STEPS {
            let ty = self.sh(e.ty());
            if self.is_var(ty) {
                break;
            }
            all.push(ty);
            if mods(ty) != 0 {
                if self.der(ty).0 > MUTREF {
                    break;
                }
                e = self.deref(e);
                continue;
            }
            if let Lt::Array(of, _) = self.lk(ty) {
                let slice = self.mkslice(of);
                all.push(slice);
                break;
            }
            let Some(Some(next)) = unless_wrong(|| self.over_deref(e)) else {
                break;
            };
            e = next;
        }
        all
    }
    /// Has type `ty` the member `def`, by itself or by a trait?
    pub(super) fn has_member(&mut self, ty: Ty, def: Def) -> bool {
        let g = self.g;
        let (home, of) = match dk(def) {
            d::FN => (g.fns[FnId::of(def)].home, g.fns[FnId::of(def)].self_ty),
            _ => (g.consts[ConstId::of(def)].home, g.consts[ConstId::of(def)].self_ty),
        };
        // `members` has none of an impl of a trait.
        unless_wrong(|| match home.as_trait() {
            None => self.usable(def) && self.may_be(of, ty),
            Some(tr) => self.applies_anywhere(tr, ty),
        })
        .unwrap_or(false)
    }
    /// Is there an `impl<T: ..> Trait for T` that may be for `ty`?
    pub(super) fn has_blanket(&self, tr: TraitId, ty: Ty) -> bool {
        let g = self.g;
        let known = self.norm(ty, false);
        let is_pointer = mods(known) == 0
            && (matches!(self.lk_any(known), Lt::FnPtr(..))
                || !known.is_local() && matches!(g.itself(known), Some(Tk::FnPtr(..))));
        let of_trait = |tr: TraitId| g.all(&g.timpls).map(|i| &g.timpls[i]).filter(move |im| im.tr == tr);
        of_trait(tr).any(|im| {
            if im.args.is_local() {
                return false;
            }
            let of = g.trargs(tr, &im.args)[0];
            let mut bounds = g.bounds.slice(im.b0 as usize, im.nb as usize).iter();
            mods(of) == 0
                && matches!(g.itself(of), Some(Tk::Param(_)))
                && bounds.all(|bound| {
                    let is_asked = bound.tr.is_trait() && !bound.args.is_local();
                    // Fn pointers have this trait without an impl.
                    let of_pointers = || g.name(g.traits[bound.tr.expect_trait()].name) == "FnPtr";
                    is_pointer && is_asked && of_pointers()
                        || !is_asked
                        || g.trargs(bound.tr.expect_trait(), &bound.args)[0] != of
                        || of_trait(bound.tr.expect_trait()).next().is_none() && !of_pointers()
                        || self.implements_any(bound.tr.expect_trait(), ty)
                })
        })
    }
    /// `error`: `ty` has no `kind` with the name at `tok`. Its definition is marked if it is of this crate.
    fn with_definition(&self, ty: Ty, kind: &str, tok: u32, error: CompileError) -> CompileError {
        let g = self.g;
        let ty = self.sh(ty);
        if mods(ty) != 0 {
            return error;
        }
        if self.is_type_param(ty) {
            let name = crate::wording::with_names(g, &self.tn(ty), tok);
            let label = format!("{kind} `{}` not found for this type parameter", g.tok_text(g.tok(tok)));
            return match crate::around::declared_param(g, tok, &name) {
                Some(place) => error.beside(place.tok, place.extent, label),
                None => error,
            };
        }
        let Some(of) = self.adt_of(ty).map(|a| &g.adts[a]) else {
            return error;
        };
        let def = of.ty.def();
        let Some(place) = crate::importable::place_of(g, def, String::new()).filter(|place| g.own(place.tok)) else {
            return error;
        };
        let name = g.tok_text(g.tok(tok));
        let label = if kind == "variant" {
            format!("variant `{name}` not found here")
        } else {
            format!("{kind} `{name}` not found for this {}", crate::wording::adt_kind(of))
        };
        error.beside(place.tok, Extent::Definition, label)
    }
    /// The member of one of these types that is most like `name`.
    pub(super) fn similar_member(&mut self, types: &[Ty], name: &str, only_methods: bool) -> Option<Member> {
        let g = self.g;
        let limit = name.chars().count().max(3) / 3;
        let others = other_names(g).get(name).map_or(&[][..], |others| others);
        let others: Vec<Def> = others.iter().map(|other| other.def).collect();
        let mut found: Members = vec![];
        for member in members(g) {
            let Member { name: sym, def } = *member;
            let fits = !only_methods || dk(def) == d::FN && g.fns[FnId::of(def)].has_self;
            if !fits || g.name(sym) == name {
                continue;
            }
            let is_near = distance_with_parts(name, g.name(sym), limit).is_some() || others.contains(&def);
            let is_named = || {
                let home = match dk(def) {
                    d::FN => g.fns[FnId::of(def)].home,
                    _ => g.consts[ConstId::of(def)].home,
                };
                let is_seen = |tr: TraitId| crate::importable::is_accessible(g, tr, self.module);
                home.as_trait().is_none_or(is_seen) && crate::importable::place_of(g, def, String::new()).is_some()
            };
            let is_open = || !crate::stability::unstable_item(g, def, self.p);
            if is_near && is_open() && is_named() && types.iter().any(|ty| self.has_member(*ty, def)) {
                found.push(*member);
            }
        }
        // What two traits have is not proposed, unless the type itself has it.
        let is_own = |def: Def| match dk(def) {
            d::FN => g.fns[FnId::of(def)].home.is_own(),
            _ => g.consts[ConstId::of(def)].home.is_own(),
        };
        let own: Vec<u32> = found.iter().filter(|x| is_own(x.def)).map(|x| x.name).collect();
        let all: Vec<u32> = found.iter().map(|x| x.name).collect();
        found.retain(|x| {
            is_own(x.def) || !own.contains(&x.name) && all.iter().filter(|name| **name == x.name).count() == 1
        });
        if let Some(i) = found.iter().position(|x| others.contains(&x.def)) {
            return Some(found.swap_remove(i));
        }
        let names: Vec<&str> = found.iter().map(|x| g.name(x.name)).collect();
        let best = best_match_with_parts(&names, name, None)?;
        found.into_iter().find(|x| g.name(x.name) == best)
    }
    /// The help that names member `def` in the place of the name at `tok`.
    pub(super) fn meant_member(&self, tok: u32, member: Member, is_method_call: bool) -> Remark {
        let g = self.g;
        let Member { name: sym, def } = member;
        let arguments = arguments(g, tok);
        let (kind, takes) = match dk(def) {
            d::FN if g.fns[FnId::of(def)].has_self => {
                ("a method", Some(g.fns[FnId::of(def)].params.len().saturating_sub(1) as usize))
            }
            d::FN => ("an associated function", Some(g.fns[FnId::of(def)].params.len() as usize)),
            _ => ("an associated constant", None),
        };
        let text = format!("there is {kind} `{}` with a similar name", g.name(sym));
        let is_alike = match takes {
            Some(takes) => arguments == Some(takes),
            None => !is_method_call && arguments.unwrap_or(0) == 0,
        };
        if is_alike {
            return replaced(&text, tok, g.name(sym));
        }
        let place = crate::importable::place_of(g, def, String::new());
        let container = place.as_ref().filter(|_| kind != "an associated function").map(|place| {
            let mut tok = crate::around::opener(g, place.tok);
            while ![kw(s::IMPL), kw(s::TRAIT)].contains(&g.tok(tok)) && g.tok(tok).kind() != k::EOF {
                tok -= 1;
            }
            tok = crate::attr::head_of(g, tok);
            Labelled { tok, extent: Extent::Line, label: String::new() }
        });
        let other = if kind == "a method" && arguments.is_some() {
            ", but with different arguments"
        } else {
            ""
        };
        Remark {
            level: "help",
            ..note(format!("{text}{other}"), place.into_iter().chain(container).collect())
        }
    }
    /// `error`: `ty` has no item with the name at `tok`. With what may have been meant.
    pub(super) fn with_similar_item(&mut self, ty: Ty, tok: u32, error: CompileError) -> CompileError {
        if !self.explains() || tok >= crate::X0 {
            return error;
        }
        let is_enum = self.adt_of(ty).is_some_and(|a| self.g.adts[a].is_enum());
        if error.msg.starts_with("no variant named") {
            return self.with_definition(ty, "variant", tok, error);
        }
        let kind = if is_enum {
            "variant, associated function, or constant"
        } else {
            "associated function or constant"
        };
        let mut error = self.with_definition(ty, kind, tok, error);
        if arguments(self.g, tok).is_some() {
            error = self.with_makers(ty, error);
        }
        let ty = self.sh(ty);
        let missing = super::nomethod::Missing {
            tok,
            name: self.g.tok(tok).payload(),
            ty,
            types: vec![ty],
            of: self.tn(ty),
            is_method: false,
        };
        let error = match self.found_for(&missing, kind) {
            Some(text) => error.note(text),
            None => error,
        };
        let error = self.with_trait(&missing, false, error);
        let name = self.g.tok_text(self.g.tok(tok));
        match self.similar_member(&[ty], name.as_ref(), false) {
            Some(meant) => error.remark(self.meant_member(tok, meant, false)),
            None => error,
        }
    }
    /// `error`: enum `ty` has no variant with the name at `tok`. `in_pattern`: is that in a pattern?
    pub(super) fn with_similar_variant(&self, ty: Ty, tok: u32, in_pattern: bool, error: CompileError) -> CompileError {
        let g = self.g;
        let Some(of) = self.adt_of(ty).map(|a| &g.adts[a]).filter(|of| of.is_enum()) else {
            return error;
        };
        if !self.explains() || tok >= crate::X0 {
            return error;
        }
        let variants: Vec<&Variant> = (of.variants..of.variants + of.nvariants)
            .map(|v| &g.variants[v as usize])
            .collect();
        let names: Vec<&str> = variants.iter().map(|variant| g.name(variant.name)).collect();
        let Some(best) = best_match(&names, g.tok_text(g.tok(tok)).as_ref(), None) else {
            return error;
        };
        let variant = variants[names.iter().position(|name| *name == best).unwrap()];
        let fields = (variant.fields..variant.fields + variant.nfields).map(|i| &g.fields[i as usize]);
        // What is behind the name changes as well.
        let is_value = !in_pattern && matches!(g.tok(tok + 1).kind(), k::SEMI | k::LP | k::LC);
        let end = if matches!(g.tok(tok + 1).kind(), k::LP | k::LC) {
            tok + 2 + g.tok(tok + 1).payload()
        } else {
            tok + 1
        };
        let given = arguments(g, tok);
        let (end, behind) = match variant.kind {
            Form::Named if is_value => {
                let fields: Vec<String> = fields.map(|field| format!("{}: /* value */", g.name(field.name))).collect();
                let list = if fields.is_empty() {
                    "{}".into()
                } else {
                    format!("{{ {} }}", fields.join(", "))
                };
                (end, format!(" {list}"))
            }
            Form::Tuple if is_value && given != Some(variant.nfields as usize) => {
                let fields: Vec<String> = fields.map(|field| format!("/* {} */", self.tn(field.ty))).collect();
                (end, format!("({})", fields.join(", ")))
            }
            Form::Named | Form::Tuple => (tok + 1, String::new()),
            _ if is_value => (end, String::new()),
            _ => (tok + 1, String::new()),
        };
        let edit = Edit { from: tok, to: end, is_behind: false, with: format!("{best}{behind}") };
        error.remark(Remark {
            level: "help",
            text: "there is a variant with a similar name".into(),
            ways: vec![vec![edit]],
            applicability: Applicability::HasPlaceholders,
            ..Remark::default()
        })
    }
    /// The fields of `ty` that can be named here, with their types. None if all are private: then what it leads to is
    /// meant.
    pub(super) fn open_fields(&mut self, ty: Ty) -> Option<Vec<(String, Ty)>> {
        let g = self.g;
        if mods(ty) != 0 {
            return None;
        }
        if let Lt::Tuple(s) = self.lk(ty) {
            return Some((0..s.len()).map(|i| (i.to_string(), self.telem(s, i))).collect());
        }
        let of = self.adt_of(ty).map(|a| &g.adts[a]).filter(|of| !of.is_enum())?;
        let is_open = |i: &u32| g.sees(g.fields[(of.fields + i) as usize].vis & !LEAK, self.module);
        let open: Vec<u32> = (0..of.nfields).filter(is_open).collect();
        if open.is_empty() && of.nfields != 0 || of.nfields == 0 && of.kind != Form::Named {
            return None;
        }
        let name = |i: u32| {
            if of.kind == Form::Tuple {
                i.to_string()
            } else {
                g.name(g.fields[(of.fields + i) as usize].name).to_string()
            }
        };
        Some(
            open.into_iter()
                .map(|i| (name(i), self.type_of_field(ty, of.fields + i)))
                .collect(),
        )
    }
    /// The way from a value of type `ty` to a field `name` within its fields, as `a.b.`.
    fn way_to_field(&mut self, ty: Ty, name: &str, depth: usize) -> Option<String> {
        let mut ty = self.sh(ty);
        while mods(ty) != 0 {
            ty = self.deref_ty(ty).1;
        }
        let fields = self.open_fields(ty)?;
        if fields.iter().any(|field| field.0 == name) {
            return Some(String::new());
        }
        if depth == MOST_WITHIN {
            return None;
        }
        fields
            .into_iter()
            .find_map(|(own, ty)| self.way_to_field(ty, name, depth + 1).map(|way| format!("{own}.{way}")))
    }
    /// `error`: `e` has no field `name`, which is at `tok`.
    #[cold]
    pub(super) fn with_similar_field(&mut self, e: E, tok: u32, name: &str, error: CompileError) -> CompileError {
        if !self.explains() || tok >= crate::X0 {
            return error;
        }
        let mut steps = unless_wrong(|| self.steps(e)).unwrap_or_default();
        // Of an `Option` that of what is in it.
        let mut unwrap = "";
        let within = steps.first().and_then(|ty| self.within_option(*ty));
        if let Some(within) = within {
            (steps, unwrap) = (vec![within], "unwrap().");
        }
        let mut error = error;
        for ty in steps {
            let Some(fields) = unless_wrong(|| self.open_fields(ty)).flatten() else {
                continue;
            };
            let mut ways: Vec<String> = vec![];
            for (own, ty) in &fields {
                if own == name {
                    ways.push(String::new());
                } else if let Some(way) = unless_wrong(|| self.way_to_field(*ty, name, 1)).flatten() {
                    ways.push(format!("{own}.{way}"));
                }
            }
            ways.sort();
            let names: Vec<&str> = fields.iter().map(|field| &field.0[..]).collect();
            if !ways.is_empty() {
                let (some, have) = if ways.len() > 1 {
                    ("some", "have")
                } else {
                    ("one", "has")
                };
                let edit = |way: &String| vec![Edit::before(tok, format!("{unwrap}{way}"))];
                error = error.remark(Remark {
                    level: "help",
                    text: format!("{some} of the expressions' fields {have} a field of the same name"),
                    ways: ways.iter().map(edit).collect(),
                    applicability: Applicability::MaybeIncorrect,
                    ..Remark::default()
                });
            } else if let Some(best) = field_like(&names, name) {
                error = error.remark(replaced("a field with a similar name exists", tok, &format!("{unwrap}{best}")));
            } else if !names.is_empty() {
                let are = if names.len() == 1 { " is" } else { "s are" };
                error = error.note(format!("available field{are}: {}", available(&names)));
            }
        }
        error
    }
    /// Fails if `e`, which has type `shown` and no field with the name at the cursor, has a method of that name.
    #[cold]
    pub(super) fn no_method_as_field(&mut self, e: E, shown: &str) {
        let (g, at) = (self.g, self.p);
        let name = g.tok(at).payload();
        let types = unless_wrong(|| self.steps(e)).unwrap_or_default();
        let all = members(g);
        let mut methods = all
            .iter()
            .filter(|x| x.name == name && dk(x.def) == d::FN && g.fns[FnId::of(x.def)].has_self);
        let Some(&Member { def, .. }) = methods.find(|x| types.iter().any(|ty| self.has_member(*ty, x.def))) else {
            return;
        };
        let msg = format!("attempted to take value of method `{}` on type `{shown}`", g.name(name));
        let error = CompileError::new(at, msg).with_code(615);
        let is_assigned = g.tok(at + 1) == k::EQ || (k::MULEQ..=k::OREQ).contains(&g.tok(at + 1));
        if is_assigned {
            error.help("methods are immutable and cannot be assigned to").raise();
        }
        let list = vec!["_"; g.fns[FnId::of(def)].params.len().saturating_sub(1) as usize].join(", ");
        let edit = Edit { from: at + 1, to: at + 1, is_behind: true, with: format!("({list})") };
        let help = Remark {
            level: "help",
            text: "use parentheses to call the method".into(),
            ways: vec![vec![edit]],
            applicability: if list.is_empty() {
                Applicability::MaybeIncorrect
            } else {
                Applicability::HasPlaceholders
            },
            ..Remark::default()
        };
        error.remark(help).raise()
    }
    /// What is in an `Option` or a `Result` if all is well.
    pub(super) fn within_option(&mut self, ty: Ty) -> Option<Ty> {
        let of = (mods(ty) == 0).then(|| self.adt_of(ty)).flatten()?;
        let name = self.g.name(self.g.adts[of].name);
        if !["Option", "Result"].contains(&name) || self.g.own(self.g.adts[of].tok) {
            return None;
        }
        let Lt::App(_, arguments) = self.lk(ty) else {
            return None;
        };
        Some(self.telem(arguments, 0))
    }
    /// `error`: `ty::owner` in `owner { name: .. }`, whose fields are the `n` from `fields` on, has none with the name
    /// at `tok`.
    pub(super) fn with_similar_part(
        &self,
        owner: &str,
        tok: u32,
        fields: (u32, u32),
        error: CompileError,
    ) -> CompileError {
        let g = self.g;
        if !self.explains() || tok >= crate::X0 {
            return error;
        }
        let open = crate::around::opener(g, tok);
        let given: Vec<u32> = crate::recover::list(g, open + 1, open + g.tok(open).payload())
            .into_iter()
            .map(|q| g.tok(q))
            .collect();
        let is_free = |field: &&Field| !given.contains(&tok_of(field.name)) && g.sees(field.vis & !LEAK, self.module);
        let names: Vec<&str> = g
            .fields
            .slice(fields.0 as usize, fields.1 as usize)
            .iter()
            .filter(is_free)
            .map(|field| g.name(field.name))
            .collect();
        // Those of a tuple struct have no names.
        if (fields.0..fields.0 + fields.1).any(|i| g.fields[i as usize].name == 0) {
            return self.tuple_with_names(owner, tok, fields.0, error);
        }
        if let Some(best) = field_like(&names, g.tok_text(g.tok(tok)).as_ref()) {
            return error
                .label("unknown field")
                .remark(replaced("a field with a similar name exists", tok, best));
        }
        let error = error.label(format!("`{owner}` does not have this field"));
        if names.is_empty() {
            error.note("all struct fields are already assigned")
        } else {
            error.note(format!("available fields are: {}", available(&names)))
        }
    }
    /// `error`: the pattern whose fields are the `n` from `fields` on names one at `tok` that is not there. If only one
    /// is left, that is meant.
    pub(super) fn with_only_field(
        &self,
        owner: &str,
        tok: u32,
        fields: (u32, u32),
        error: CompileError,
    ) -> CompileError {
        let g = self.g;
        if !self.explains() || tok >= crate::X0 {
            return error;
        }
        let open = crate::around::opener(g, tok);
        let named = |q: u32| (q..q + 3).map(|q| g.tok(q)).find(|word| word.kind() == k::IDENT);
        let given: Vec<u32> = crate::recover::list(g, open + 1, open + g.tok(open).payload())
            .into_iter()
            .filter_map(named)
            .collect();
        let all = g.fields.slice(fields.0 as usize, fields.1 as usize);
        let mut left = all.iter().filter(|field| !given.contains(&tok_of(field.name)));
        let (Some(only), None) = (left.next(), left.next()) else {
            return error;
        };
        let only = g.name(only.name);
        if best_match(&[only], g.tok_text(g.tok(tok)).as_ref(), None).is_some() {
            return error.remark(replaced("a field with a similar name exists", tok, only));
        }
        error.beside(tok, Extent::Token, format!("help: `{owner}` has a field named `{only}`"))
    }
}

fn tok_of(name: u32) -> u32 {
    tok(k::IDENT, name)
}
