//! The fields of structs, enums and unions. They are read when somebody first asks for them, as the length of an array
//! in one may need another.
use crate::{
    door::{declared::Header, rows::Rows},
    glob::*,
    lex::*,
};

/// Reads the fields of `adt`, unless that is done. Serial until all are read.
#[inline]
pub fn need(g: &G, adt: AdtId) {
    if g.adts[adt].state != FieldsAre::Read {
        read(g, adt);
    }
}

/// Calls `list` for each list of fields in the text of `a`, with the place where it begins and its form: for that of a
/// struct, or for those of all variants.
fn each_list(g: &G, a: &Adt, mut list: impl FnMut(Option<VariantId>, u32, Form)) {
    if !a.is_enum() {
        return list(None, a.tok, a.kind);
    }
    let mut p = a.tok + 1;
    for v in a.variants.run(a.nvariants) {
        p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
        let (kind, value) = (g.variants[v].kind, g.variants[v].tok);
        list(Some(v), p, kind);
        if kind != Form::Unit {
            p += g.tok(p).payload() + 1;
        }
        if value != 0 {
            p = g.skip_expr(p + 1);
        }
        p += 1;
    }
}

/// Reads the fields of one struct, enum or union.
struct Reader<'g> {
    g: &'g G,
    rows: Rows<'g>,
    header: &'g Header,
    adt: AdtId,
    a: Adt,
    /// Those of all variants so far, which are to lie side by side in `G::fields`. Others may be read in between.
    found: Vec<Field>,
    is_spoiled: bool,
}

#[inline(never)]
fn read(g: &G, adt: AdtId) {
    let x = g.adts.at(adt);
    let a = *x;
    if a.state == FieldsAre::Reading {
        cyclic(g, &a);
    }
    x.state = FieldsAre::Reading;
    let mut rows = Rows::new(g);
    let header = rows.header_of_type(adt);
    let mut reader = Reader { g, rows, header, adt, a, found: vec![], is_spoiled: false };
    each_list(g, &a, |variant, p, kind| {
        let first = reader.found.len();
        if kind != Form::Unit {
            reader.list(p, kind);
        }
        // As if they were the first of all: where they begin is known below.
        let list = (FieldId::at(first as u32), (reader.found.len() - first) as u32);
        match variant {
            None => (x.fields, x.nfields) = list,
            Some(v) => {
                let v = g.variants.at(v);
                (v.fields, v.nfields) = list;
            }
        }
    });
    if reader.is_spoiled || reader.rows.met_error {
        g.spoiled.lock().unwrap().push(adt);
    }
    let found = reader.found;
    // Its lifetimes are looked at once more, by its text.
    g.note_life(LifeIn::Adt, adt.row());
    let f0 = g.fields.extend(&found);
    (x.f0, x.nf) = (f0, found.len() as u32);
    x.fields = f0.nth(x.fields.bits());
    if a.is_enum() {
        for v in a.variants.run(a.nvariants) {
            let v = g.variants.at(v);
            v.fields = f0.nth(v.fields.bits());
        }
    } else if let Some(last) = found.last() {
        x.tail = tail(g, &a, adt, last.ty);
    }
    x.state = FieldsAre::Read;
}

impl Reader<'_> {
    /// The list whose bracket is at `p`.
    fn list(&mut self, mut p: u32, kind: Form) {
        let g = self.g;
        let first = self.found.len();
        let end = p + g.tok(p).payload();
        p += 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end {
                break;
            }
            let next = guard(|| self.field(p, end, kind, first));
            p = next.unwrap_or_else(|error| {
                crate::fail::gather(g, || error.raise());
                self.is_spoiled = true;
                let next = g.skip_field(p, end);
                next - u32::from(g.tok(next - 1) == k::COMMA)
            });
            if p < end {
                if g.tok(p) == k::EQ {
                    fail(p, "default values on fields are experimental");
                }
                if g.tok(p) != k::COMMA {
                    fail(p, "expected `,`");
                }
                p += 1;
            }
        }
    }
    /// The field at `p`, behind its attributes, of the list that ends at `end` and whose fields begin at `first`.
    /// Returns where it ends.
    fn field(&mut self, mut p: u32, end: u32, kind: Form, first: usize) -> u32 {
        let (g, a) = (self.g, self.a);
        // Fields of variants are as visible as the enum.
        let vis = if !a.is_enum() {
            crate::collect::vis_at(g, a.module, &mut p)
        } else if g.tok(p) == kw(s::PUB) {
            crate::definitions::no_visibility(g, p, crate::definitions::OF_ENUM);
            a.vis
        } else {
            a.vis
        };
        let name = if kind == Form::Named {
            if g.tok(p).kind() != k::IDENT || g.tok(p + 1) != k::COLON {
                fail(p, "expected field");
            }
            p += 2;
            g.tok(p - 2).payload()
        } else {
            (self.found.len() - first) as u32
        };
        let ty = self.rows.type_at(self.header, a.module, p);
        let behind = g.end_of_type(p);
        let is_last = !a.is_enum() && a.repr & crate::attr::UNION == 0 && behind + 1 >= end;
        self.sized(ty, p, is_last);
        if kind == Form::Named && self.found[first..].iter().any(|f| f.name == name) {
            fail(p - 2, format!("field `{}` is already declared", g.name(name)));
        }
        let leaks = g.hidden(ty, vis).is_some();
        let vis = if a.is_enum() { ModId::TOP } else { vis };
        self.found
            .push(Field { name, ty, off: Told::new(0), vis: Vis::from(vis).leaking(leaks), tok: p });
        behind
    }
    /// Only the last field of a struct may have a type without a size.
    fn sized(&mut self, ty: Ty, p: u32, is_last: bool) {
        let g = self.g;
        let is_plain = !ty.is_prim() && !ty.is_local() && mods(ty) == 0;
        // What a struct of another type ends in is known with its fields.
        if let (true, Tk::App(d, ..) | Tk::Struct(d)) = (is_plain, if is_plain { g.look(ty) } else { Tk::Prim }) {
            if g.adts[d].state == FieldsAre::Unread && !g.adts[d].is_enum() {
                need(g, d);
            }
        }
        if is_last {
            return;
        }
        if g.lacking(ty) {
            lacks_size(g, ty, p);
        }
        let end = if is_plain && g.tail(ty) == OPEN_TAIL {
            g.tail_type(ty)
        } else {
            ty
        };
        let bounds = g.bounds.slice(self.a.b0, self.a.nb as usize);
        if end.is_param() && crate::fx::relaxed(g, self.adt, end.param_number()) && !g.asks_size(end, bounds) {
            lacks_size(g, ty, p);
        }
    }
}

#[cold]
fn lacks_size(g: &G, ty: Ty, at: u32) -> ! {
    fail(at, format!("the size for values of type `{}` cannot be known at compilation time", g.tyname(ty)))
}
/// What a struct ends in whose last field has type `t`: see `Adt::tail`.
fn tail(g: &G, a: &Adt, adt: AdtId, mut t: Ty) -> Ty {
    let bounds = g.bounds.slice(a.b0, a.nb as usize);
    loop {
        if mods(t) != 0 || t.is_sized_prim() || t.is_local() {
            return t::UNIT;
        }
        let is_open = match g.look(t) {
            _ if t == t::STR => true,
            Tk::Slice(_) | Tk::Dyn(..) => true,
            Tk::Struct(d) if g.adts[d].repr & crate::attr::FOREIGN != 0 => true,
            Tk::Param(i) => crate::fx::relaxed(g, adt, i) && !g.asks_size(t, bounds),
            Tk::Proj(..) => g.open_proj(t) && !g.asks_size(t, bounds),
            _ => {
                t = g.tail_type(t);
                continue;
            }
        };
        return if is_open { t } else { t::UNIT };
    }
}

/// The length of an array in `a`, which is being read, needs `a`.
#[cold]
fn cyclic(g: &G, a: &Adt) -> ! {
    let mut q = a.tok;
    while !matches!(g.tok(q).kind(), k::LC | k::LP | k::SEMI) {
        q += 1;
    }
    let end = q + if g.tok(q) == k::SEMI { 0 } else { g.tok(q).payload() };
    // The end of the last `[ ]` that began.
    let mut in_brackets = 0;
    while q < end {
        let t = g.tok(q);
        if t.kind() == k::LB {
            in_brackets = q + t.payload();
        }
        if q < in_brackets && t.payload() == a.name && t.kind() == k::IDENT {
            fail(q, "cycle detected when evaluating type-level constant");
        }
        q += 1;
    }
    fail(a.tok, format!("cycle detected when computing the fields of `{}`", g.name(a.name)))
}
