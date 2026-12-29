//! A struct or variant used as if it were of another kind: `E::A` where it has fields, `S { a }` for `struct S(u8)`.
//! What it is, where it is defined, and how it is written.
use super::*;
use crate::fail::{Applicability, Edit, Labelled, Remark};
use crate::marks::Extent;

/// A struct or variant.
struct Shape {
    adt: AdtId,
    variant: Option<VariantId>,
    /// 0 with braces, 1 with parentheses, 2 without fields
    kind: Form,
    fields: FieldId,
    count: u32,
}

fn help(text: impl Into<String>, way: Vec<Edit>, applicability: Applicability) -> Remark {
    Remark {
        level: "help",
        text: text.into(),
        ways: vec![way],
        applicability,
        ..Remark::default()
    }
}

fn replaced(from: u32, to: u32, with: impl Into<String>) -> Edit {
    Edit { from, to, is_behind: false, with: with.into() }
}

impl Shape {
    fn of(g: &G, def: Def) -> Option<Shape> {
        if dk(def) == d::VARIANT {
            let v = &g.variants[VariantId::of(def)];
            return Some(Shape {
                adt: v.adt,
                variant: Some(VariantId::of(def)),
                kind: v.kind,
                fields: v.fields,
                count: v.nfields,
            });
        }
        let adt = match dk(def) {
            d::CTOR => AdtId::of(def),
            d::TYPE => match g.tys[def.ty()] {
                Tk::Struct(a) | Tk::App(a, ..) => a,
                _ => return None,
            },
            _ => return None,
        };
        let a = &g.adts[adt];
        (!a.is_enum()).then_some(Shape { adt, variant: None, kind: a.kind, fields: a.fields, count: a.nfields })
    }
    /// Its definition as a whole, or only the name. None if it is not of this program.
    fn place(&self, g: &G, is_whole: bool, label: String) -> Option<Labelled> {
        let a = &g.adts[self.adt];
        if a.tok == 0 || !g.mine(a.tok) || g.old_spot(a.tok).is_some() {
            return None;
        }
        let Some(variant) = self.variant else {
            let head = crate::attr::head_of(g, a.tok - 1);
            if is_whole {
                return Some(Labelled { tok: head, extent: Extent::Item, label });
            }
            let is_name = |q: &u32| g.tok(*q) == tok(k::IDENT, a.name);
            let name = (head..=a.tok).find(is_name)?;
            return Some(Labelled { tok: name, extent: Extent::Token, label });
        };
        let name = crate::attr::variant_at(g, a, variant.behind(a.variants));
        let has_fields = is_whole && matches!(g.tok(name + 1).kind(), k::LP | k::LC);
        let end = if has_fields { g.behind_tree(name + 1) } else { name + 1 };
        Some(Labelled { tok: name, extent: Extent::UpTo(end), label })
    }
    fn field_names<'g>(&self, g: &'g G) -> Vec<&'g str> {
        let fields = g.fields.slice(self.fields, self.count as usize);
        fields.iter().map(|field| g.name(field.name)).collect()
    }
}

/// What is written between the brackets at `open`, part by part.
fn written(g: &G, open: u32) -> Vec<String> {
    let parts = crate::recover::list(g, open + 1, open + g.tok(open).payload());
    let text = |start: u32| {
        let end = crate::recover::part_end(g, start, open + g.tok(open).payload()) - 1;
        let to = g.offset(end) + g.text_len(end);
        String::from_utf8_lossy(&g.src[g.offset(start)..to]).into_owned()
    };
    parts.into_iter().map(text).collect()
}

impl Fx<'_> {
    /// `e`: there is no value for the path `start..end`. But `def` has that name among the types.
    #[cold]
    pub(super) fn among_types(&self, e: CompileError, def: Def, start: u32, end: u32) -> CompileError {
        let g = self.g;
        if def.is_none() || start >= crate::X0 || g.old_spot(start).is_some() {
            return e;
        }
        let path = self.path_text(start, end);
        let kind = match dk(def) {
            d::TYPE if (def.ty()).is_prim() => "builtin type",
            _ => crate::wording::kind_of_def(g, def),
        };
        let article = if kind.starts_with(['a', 'e', 'i', 'o']) {
            "an"
        } else {
            "a"
        };
        let e = e.note(format!("{article} {kind} named `{path}` exists in another namespace"));
        let is_called = g.tok(end).kind() == k::LP;
        let in_pattern = e.has_code("E0532");
        let is_open = |shape: &Shape| shape.kind == Form::Named && kind != "union" && g.mine(g.adts[shape.adt].tok);
        let Some(shape) = Shape::of(g, def).filter(is_open) else {
            // `let x = Type;`
            let is_whole = g.tok(start - 1) == k::EQ && g.tok(start - 3) == kw(s::LET) && g.tok(end) == k::SEMI;
            if !is_whole || kind == "enum" {
                return e;
            }
            let name = g.tok_text(g.tok(start - 2));
            let way = vec![replaced(start - 2, start, format!("{name}:"))];
            let text = "you might have meant to use `:` for type annotation";
            return e.unlabelled().remark(help(text, way, Applicability::MaybeIncorrect));
        };
        let behind = if is_called { g.behind_tree(end) } else { end };
        let mut e = e.unlabelled().marking(Extent::UpTo(behind));
        let place = shape.place(g, true, format!("`{path}` defined here"));
        e.more.get_or_insert_default().beside.extend(place);
        let names = shape.field_names(g);
        let given = if is_called { written(g, end) } else { vec![] };
        let last = g.tok_text(g.tok(end - 1));
        let with = |list: String| {
            if is_called {
                replaced(end - 1, behind, format!("{last}{list}"))
            } else {
                Edit::behind(end - 1, list)
            }
        };
        if !in_pattern && !names.is_empty() && names.len() == given.len() {
            let list: Vec<String> = names
                .iter()
                .zip(&given)
                .map(|(name, value)| format!("{name}: {value}"))
                .collect();
            let way = vec![with(format!("{{{}}}", list.join(", ")))];
            let text = "use struct literal syntax instead of calling";
            return e.remark(help(text, way, Applicability::MaybeIncorrect));
        }
        let named = |(i, name): (usize, &&str)| match given.get(i) {
            _ if !in_pattern => format!("{name}: val"),
            Some(pattern) if pattern != name => format!("{name}: {pattern}"),
            _ => name.to_string(),
        };
        let list: Vec<String> = names.iter().enumerate().map(named).collect();
        let list = if list.is_empty() {
            " {}".into()
        } else {
            format!(" {{ {} }}", list.join(", "))
        };
        let syntax = if in_pattern { "pattern" } else { "literal" };
        let text = format!("use struct {syntax} syntax instead");
        e.remark(help(text, vec![with(list)], Applicability::HasPlaceholders))
    }
}

