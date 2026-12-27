//! A struct or variant used as if it were of another kind: `E::A` where it has fields, `S { a }` for `struct S(u8)`.
//! What it is, where it is defined, and how it is written.
use super::*;
use crate::distance::best_match;
use crate::fail::{Applicability, Edit, Labelled, Remark};
use crate::marks::Extent;

/// A struct or variant.
struct Shape {
    adt: AdtId,
    variant: Option<u32>,
    /// 0 with braces, 1 with parentheses, 2 without fields
    kind: Form,
    fields: u32,
    count: u32,
}

const UNIT: &str = "unit struct, unit variant or constant";

fn note(text: String, places: Vec<Labelled>) -> Remark {
    Remark { level: "note", text, places, ..Remark::default() }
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
            let v = &g.variants[di(def)];
            return Some(Shape {
                adt: v.adt,
                variant: Some(di(def) as u32),
                kind: v.kind,
                fields: v.fields,
                count: v.nfields,
            });
        }
        let adt = match dk(def) {
            d::CTOR => AdtId::of(def),
            d::TYPE => match g.tys[di(def) as Ty] {
                Tk::Struct(a) | Tk::App(a, ..) => a,
                _ => return None,
            },
            _ => return None,
        };
        let a = &g.adts[adt];
        (!a.is_enum()).then_some(Shape { adt, variant: None, kind: a.kind, fields: a.fields, count: a.nfields })
    }
    /// "tuple variant"
    fn name_of_kind(&self) -> &'static str {
        match (self.variant.is_some(), self.kind) {
            (true, Form::Named) => "struct variant",
            (true, Form::Tuple) => "tuple variant",
            (true, _) => "unit variant",
            (false, Form::Named) => "struct",
            (false, Form::Tuple) => "tuple struct",
            (false, _) => "unit struct",
        }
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
        let name = crate::attr::variant_at(g, a, variant - a.variants);
        let has_fields = is_whole && matches!(g.tok(name + 1).kind(), k::LP | k::LC);
        let end = if has_fields { g.behind_tree(name + 1) } else { name + 1 };
        Some(Labelled { tok: name, extent: Extent::UpTo(end), label })
    }
    fn field_names<'g>(&self, g: &'g G) -> Vec<&'g str> {
        let fields = g.fields.slice(self.fields as usize, self.count as usize);
        fields.iter().map(|field| g.name(field.name)).collect()
    }
    /// The variant of the same enum of this kind that has a name like this one.
    fn similar(&self, g: &G, kind: Form) -> Option<(Shape, String)> {
        let a = &g.adts[self.adt];
        let own = &g.variants[self.variant? as usize];
        let others: Vec<u32> = (a.variants..a.variants + a.nvariants)
            .filter(|v| g.variants[*v as usize].kind == kind)
            .collect();
        let names: Vec<&str> = others.iter().map(|v| g.name(g.variants[*v as usize].name)).collect();
        let best = best_match(&names, g.name(own.name), None)?;
        let found = others[names.iter().position(|name| *name == best)?];
        Some((Shape::of(g, mkdef(d::VARIANT, found))?, best.to_string()))
    }
}

/// `e`, with the variant that has a name like that at `name` and could stand there: the note and the help.
fn with_similar(g: &G, shape: &Shape, kind: Form, name: u32) -> (Option<Remark>, Option<Remark>) {
    let Some((other, best)) = shape.similar(g, kind) else {
        return (None, None);
    };
    let of_kind = other.name_of_kind();
    let place = other.place(g, true, String::new());
    let known = place.map(|place| note(format!("similarly named {of_kind} `{best}` defined here"), vec![place]));
    let text = format!("a {of_kind} with a similar name exists");
    (known, Some(help(text, vec![replaced(name, name + 1, best)], Applicability::MaybeIncorrect)))
}

/// What binds the names of the pattern with token `at`.
fn bindings(g: &G, at: u32) -> &'static str {
    let mut q = at;
    loop {
        q -= 1;
        let word = g.tok(q);
        match word.kind() {
            k::RP | k::RB | k::RC => q = crate::attr::open_of(g, q),
            k::LP if crate::around::own_fns(g).any(|f| f.sig == q) => return "function parameters",
            k::LC | k::SEMI | k::EOF | k::FATARROW => return "match bindings",
            _ if word == kw(s::LET) => return "let bindings",
            _ if word == kw(s::FOR) => return "for bindings",
            _ => {}
        }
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
    /// Fails: the pattern whose bracket is at `open` is not of the kind that the constructor before it has.
    #[cold]
    pub(super) fn wrong_kind_of_pattern(&self, open: u32, def: Def) -> ! {
        let g = self.g;
        let start = crate::spans::path_start(g, open - 1);
        let path = self.path_text(start, open);
        let Some(shape) = Shape::of(g, def) else {
            fail(start, format!("expected tuple struct or tuple variant, found `{path}`"));
        };
        let kind = shape.name_of_kind();
        let close = open + g.tok(open).payload();
        let is_known = start < crate::X0 && g.old_spot(start).is_none();
        if g.tok(open).kind() != k::LP {
            let msg = format!("tuple variant `{path}` written as struct variant");
            let mut e = CompileError::new(start, msg).with_code(769);
            if is_known {
                let names = vec!["_"; shape.count as usize];
                let given = written(g, open);
                let given = if given.len() == names.len() && !given.iter().any(|x| x.contains([':', '.'])) {
                    given.join(", ")
                } else {
                    names.join(", ")
                };
                // With the name, so that no space stays behind it.
                let name = g.tok_text(g.tok(open - 1));
                let way = vec![replaced(open - 1, close + 1, format!("{name}({given})"))];
                let text = "use the tuple variant pattern syntax instead";
                e = e.remark(help(text, way, Applicability::MaybeIncorrect));
            }
            e.raise();
        }
        let msg = format!("expected tuple struct or tuple variant, found {kind} `{path}`");
        if shape.kind == Form::Named {
            let mut e = CompileError::new(start, msg).with_code(164);
            if is_known && shape.variant.is_some() {
                e = e.remark(self.with_names(&shape, open, close));
            }
            e.raise();
        }
        let mut e = CompileError::new(start, msg)
            .with_code(532)
            .unlabelled()
            .marking(Extent::UpTo(close + 1));
        if is_known {
            let place = shape.place(g, true, format!("`{path}` defined here"));
            e.more.get_or_insert_default().beside.extend(place);
            let (known, other) = with_similar(g, &shape, Form::Tuple, open - 1);
            let bare = help(
                "use the unit struct syntax instead",
                vec![replaced(open, close + 1, "")],
                Applicability::MaybeIncorrect,
            );
            e.more
                .get_or_insert_default()
                .remarks
                .extend(known.into_iter().chain([bare]).chain(other));
        }
        e.raise()
    }

    /// `E::B(x)` or `E::B` for a variant with braces: with the names of its fields.
    fn with_names(&self, shape: &Shape, from: u32, close: u32) -> Remark {
        let g = self.g;
        let names = shape.field_names(g);
        let has_list = g.tok(from).kind() == k::LP;
        let given = if has_list { written(g, from) } else { vec![] };
        let named = |(i, name): (usize, &&str)| match given.get(i) {
            Some(pattern) if pattern == name => name.to_string(),
            Some(pattern) => format!("{name}: {pattern}"),
            None => format!("{name}: _"),
        };
        let list: Vec<String> = names.iter().enumerate().map(named).collect();
        let list = if list.is_empty() {
            "{}".to_string()
        } else {
            format!("{{ {} }}", list.join(", "))
        };
        let edit = if has_list {
            replaced(from, close + 1, format!(" {list}"))
        } else {
            Edit::behind(from - 1, format!(" {list}"))
        };
        help("add the names to match a struct variant's fields", vec![edit], Applicability::MaybeIncorrect)
    }

    /// Fails: the path `start..end` is a pattern of its own, but the struct or variant that it names has fields.
    #[cold]
    pub(super) fn bare_pattern(&self, start: u32, end: u32, def: Def) -> ! {
        let g = self.g;
        let path = self.path_text(start, end);
        let Some(shape) = Shape::of(g, def) else {
            fail(start, format!("expected {UNIT}, found `{path}`"));
        };
        let kind = shape.name_of_kind();
        let is_known = start < crate::X0 && g.old_spot(start).is_none();
        if start + 1 == end && shape.kind == Form::Tuple {
            let bindings = bindings(g, start);
            let mut e = CompileError::new(start, format!("{bindings} cannot shadow {kind}s"))
                .with_code(530)
                .label(format!("cannot be named the same as a {kind}"));
            let is_whole = shape.variant.is_none();
            let place = shape.place(g, is_whole, format!("the {kind} `{path}` is defined here"));
            e.more.get_or_insert_default().beside.extend(place);
            e.raise();
        }
        let e = CompileError::new(start, format!("expected {UNIT}, found {kind} `{path}`"));
        // `Self::A`, or the name of an alias: rustc finds such a variant later than others.
        let of_enum = tok(k::IDENT, g.adts[shape.adt].name);
        if shape.kind == Form::Tuple && end - start > 2 && g.tok(end - 3) != of_enum {
            e.with_code(533).label(format!("not a {UNIT}")).marking(Extent::Path).raise();
        }
        if shape.kind == Form::Named {
            let e = e.with_code(533).label(format!("not a {UNIT}"));
            let e = e.marking(Extent::Path);
            if is_known && shape.variant.is_some() {
                e.remark(self.with_names(&shape, end, end)).raise();
            }
            e.raise();
        }
        let mut e = e.with_code(532).unlabelled().marking(Extent::Path);
        if is_known {
            let place = shape.place(g, true, format!("`{path}` defined here"));
            let list = vec!["_"; shape.count as usize].join(", ");
            let whole = help(
                "use the tuple variant pattern syntax instead",
                vec![Edit::behind(end - 1, format!("({list})"))],
                Applicability::HasPlaceholders,
            );
            let (known, other) = with_similar(g, &shape, Form::Unit, end - 1);
            let more = e.more.get_or_insert_default();
            more.beside.extend(place);
            more.remarks.extend(known.into_iter().chain([whole]).chain(other));
        }
        e.raise()
    }

    /// Fails: the name at `at` would be a variable, but is that of `def`, a constant or a constructor.
    #[cold]
    pub(super) fn cannot_shadow(&self, at: u32, def: Def) -> ! {
        let g = self.g;
        let kind = match Shape::of(g, def) {
            Some(shape) => shape.name_of_kind(),
            None if dk(def) == d::CONST && g.consts[ConstId::of(def)].kind.is_static() => "static",
            None => "constant",
        };
        let msg = format!("{} cannot shadow {kind}s", bindings(g, at));
        let mut e = CompileError::new(at, msg)
            .with_code(530)
            .label(format!("cannot be named the same as a {kind}"));
        let label = format!("the {kind} `{}` is defined here", self.path_text(at, at + 1));
        let place = crate::importable::place_of(g, def, label).filter(|place| g.own(place.tok));
        e.more.get_or_insert_default().beside.extend(place);
        e.raise()
    }

    /// Fails: the variant with braces whose name ends before the cursor is used as a value or called.
    #[cold]
    pub(super) fn bare_value(&self, def: Def, tk: u32) -> ! {
        let g = self.g;
        let end = self.p;
        let path = self.path_text(tk, end);
        let e = CompileError::new(tk, format!("expected value, found struct variant `{path}`"))
            .with_code(533)
            .marking(Extent::Path)
            .label("not a value");
        let Some(shape) = Shape::of(g, def).filter(|_| tk < crate::X0 && g.old_spot(tk).is_none()) else {
            e.raise()
        };
        let names: Vec<String> = shape.field_names(g).iter().map(|name| format!("{name}: /* value */")).collect();
        let list = if names.is_empty() {
            "{}".to_string()
        } else {
            format!("{{ {} }}", names.join(", "))
        };
        let edit = if g.tok(end).kind() == k::LP {
            replaced(end, g.behind_tree(end), format!(" {list}"))
        } else {
            Edit::behind(end - 1, format!(" {list}"))
        };
        let text = "you might have meant to create a new value of the struct";
        e.remark(help(text, vec![edit], Applicability::HasPlaceholders)).raise()
    }

    /// Fails: `owner { name: .. }` with `name` at `tok`, where the struct or variant whose fields begin at `fields` has
    /// parentheses.
    #[cold]
    pub(super) fn tuple_with_names(&self, owner: &str, tok: u32, fields: u32, e: CompileError) -> CompileError {
        let g = self.g;
        let is_it = |shape: &Shape| shape.kind == Form::Tuple && shape.fields == fields && shape.count != 0;
        let variants = g.all(&g.variants).map(|v| mkdef(d::VARIANT, v as u32));
        let structs = g.all(&g.adts).map(|a| a.def());
        let Some(shape) = variants.chain(structs).filter_map(|def| Shape::of(g, def)).find(is_it) else {
            return e;
        };
        let mut e = e.label("field does not exist");
        let place = shape.place(g, false, format!("`{owner}` defined here"));
        e.more.get_or_insert_default().beside.extend(place);
        let open = crate::around::opener(g, tok);
        let of_fields = g.fields.slice(shape.fields as usize, shape.count as usize);
        let types: Vec<String> = of_fields.iter().map(|field| format!("/* {} */", self.tn(field.ty))).collect();
        let name = g.tok_text(g.tok(open - 1));
        let end = open + g.tok(open).payload() + 1;
        let way = vec![replaced(open - 1, end, format!("{name}({})", types.join(", ")))];
        let text = format!("`{owner}` is a {}, use the appropriate syntax", shape.name_of_kind());
        e.remark(help(text, way, Applicability::HasPlaceholders))
    }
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
            d::TYPE if (di(def) as Ty) < t::NPRIM => "builtin type",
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

impl Fx<'_> {
    /// Fails if the path from `start` to the `(` at `open` is that of a struct or variant without fields, of type `ty`.
    #[cold]
    pub(super) fn unit_called(&self, ty: Ty, start: u32, open: u32) {
        let g = self.g;
        if g.tok(open - 1).kind() != k::IDENT || start >= crate::X0 || g.old_spot(start).is_some() {
            return;
        }
        if (start..open).any(|q| super::say::not_path(g.tok(q))) {
            return;
        }
        let name = g.tok(open - 1).payload();
        let Some(adt) = self.adt_of(self.sh(ty)) else { return };
        let a = &g.adts[adt];
        let variant = (a.variants..a.variants + a.nvariants).find(|v| g.variants[*v as usize].name == name);
        let def = match variant {
            Some(variant) => mkdef(d::VARIANT, variant),
            None if !a.is_enum() && a.name == name => adt.def(),
            None => return,
        };
        let Some(shape) = Shape::of(g, def).filter(|shape| shape.kind == Form::Unit) else {
            return;
        };
        let path = self.path_text(start, open);
        let close = open + g.tok(open).payload();
        let kind = if shape.variant.is_some() {
            "enum variant"
        } else {
            "struct"
        };
        let has_arguments = close != open + 1;
        let (found, defined) = if has_arguments {
            let defined = if shape.variant.is_some() {
                format!("{}::{}", g.name(a.name), g.name(name))
            } else {
                g.name(name).to_string()
            };
            (format!("`{}`", self.tn(ty)), format!("`{defined}`"))
        } else {
            (format!("{kind} `{path}`"), format!("{kind} `{path}`"))
        };
        let mut e = CompileError::new(start, format!("expected function, found {found}"))
            .with_code(618)
            .marking(Extent::Path)
            .beside(start, Extent::UpTo(close + 1), "");
        let mut place = shape.place(g, true, format!("{defined} defined here"));
        if let Some(place) = place.as_mut().filter(|place| matches!(place.extent, Extent::Item)) {
            // Without the `;`.
            place.extent = Extent::Head;
        }
        e.more.get_or_insert_default().beside.extend(place);
        if !has_arguments {
            let text = format!("`{path}` is a unit {kind}, and does not take parentheses to be constructed");
            e = e.remark(help(text, vec![replaced(open, close + 1, "")], Applicability::MachineApplicable));
        }
        e.raise()
    }
}
