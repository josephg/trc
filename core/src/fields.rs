//! The fields of structs, enums and unions. They are read when somebody first asks for them, as the length of an array
//! in one may need another.
use crate::{ceval::Evaluator, glob::*, lex::*};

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
    fx: Evaluator<'g>,
    adt: AdtId,
    a: Adt,
    /// Those of all variants so far, which are to lie side by side in `G::fields`. Others may be read in between.
    found: Vec<Field>,
}

#[inline(never)]
fn read(g: &G, adt: AdtId) {
    let x = g.adts.at(adt);
    let a = *x;
    if a.state == FieldsAre::Reading {
        cyclic(g, &a);
    }
    x.state = FieldsAre::Reading;
    let mut reader = Reader { g, fx: Evaluator::new(g), adt, a, found: vec![] };
    if a.gt != 0 {
        reader.fx.enter_adt(&a);
    }
    reader.fx.lf = 0;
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
    let Reader { fx, found, .. } = reader;
    if fx.lf != 0 || a.lt != 0 {
        g.note_life(LifeIn::Adt, adt.row());
    }
    let f0 = g.fields.extend(&found);
    (x.f0, x.nf) = (f0, found.len() as u32);
    x.fields = f0.nth(x.fields.bits());
    if a.is_enum() {
        for v in a.variants.run(a.nvariants) {
            let v = g.variants.at(v);
            v.fields = f0.nth(v.fields.bits());
        }
    } else if let Some(last) = found.last() {
        x.tail = tail(g, &a, adt, last.ty, &fx);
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
            p = self.field(p, end, kind, first);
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
            crate::definitions::no_visibility(g, p, crate::definitions::OF_ENUM)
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
        let fx = &mut self.fx;
        if a.gt == 0 {
            fx.reset_sig();
            fx.wh = a.wh;
            fx.self_ty = a.ty;
        }
        (fx.p, fx.module) = (p, a.module);
        let ty = fx.ty_unsized();
        let behind = fx.p;
        let is_last = !a.is_enum() && a.repr & crate::attr::UNION == 0 && behind + 1 >= end;
        self.sized(ty, p, is_last);
        if kind == Form::Named && self.found[first..].iter().any(|f| f.name == name) {
            fail(p - 2, format!("field `{}` is already declared", g.name(name)));
        }
        let leaks = g.hidden(ty, vis).is_some();
        let vis = if a.is_enum() { ModId::TOP } else { vis };
        self.found
            .push(Field { name, ty, off: Told::new(0), vis: Vis::from(vis).leaking(leaks) });
        behind
    }
    /// Only the last field of a struct may have a type without a size.
    fn sized(&mut self, ty: Ty, p: u32, is_last: bool) {
        let g = self.g;
        let is_plain = !ty.is_prim() && !ty.is_local() && mods(ty) == 0;
        // What a struct of another type ends in is known with its fields.
        if let (true, Tk::App(d, ..) | Tk::Struct(d)) = (is_plain, if is_plain { g.tys[ty] } else { Tk::Prim }) {
            if g.adts[d].state == FieldsAre::Unread && !g.adts[d].is_enum() {
                need(g, d);
            }
        }
        if is_last {
            return;
        }
        if self.fx.lacking(ty) {
            self.fx.no_size(ty, p);
        }
        let end = if is_plain && g.tail(ty) == OPEN_TAIL {
            g.tail_type(ty)
        } else {
            ty
        };
        let bounds = g.bounds.slice(self.a.b0, self.a.nb as usize);
        if end.is_param() && self.fx.relaxed(self.adt, end.param_number()) && !g.asks_size(end, bounds) {
            self.fx.no_size(ty, p);
        }
    }
}

/// What a struct ends in whose last field has type `t`: see `Adt::tail`.
fn tail(g: &G, a: &Adt, adt: AdtId, mut t: Ty, fx: &crate::fx::Fx) -> Ty {
    let bounds = g.bounds.slice(a.b0, a.nb as usize);
    loop {
        if mods(t) != 0 || t < t::STR || t.is_local() {
            return t::UNIT;
        }
        let is_open = match g.tys[t] {
            _ if t == t::STR => true,
            Tk::Slice(_) | Tk::Dyn(..) => true,
            Tk::Struct(d) if g.adts[d].repr & crate::attr::FOREIGN != 0 => true,
            Tk::Param(i) => fx.relaxed(adt, i) && !g.asks_size(t, bounds),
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

/// Which fields, in the order of `G::fields`, have a type that `derive(PartialEq)` takes for a number: it goes by the
/// name that is written, behind references.
#[cold]
pub fn numbers(g: &G, a: &Adt) -> Vec<bool> {
    let mut found = vec![];
    each_list(g, a, |_, mut p, kind| {
        if kind == Form::Unit {
            return;
        }
        let end = p + g.tok(p).payload();
        p += 1;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end {
                break;
            }
            let next = g.skip_field(p, end);
            if !a.is_enum() {
                crate::collect::past_vis(g, &mut p);
            }
            if kind == Form::Named {
                p += 2;
            }
            found.push(is_number(g, p));
            p = next;
        }
    });
    found
}
/// Is the type at `p` a number, a `bool`, a `char` or `()`, or a reference or pointer to one?
fn is_number(g: &G, mut p: u32) -> bool {
    loop {
        p += match g.tok(p).kind() {
            k::AND | k::ANDAND | k::LIFE | k::NTO => 1,
            k::STAR => 2,
            _ if g.tok(p) == kw(s::MUT) => 1,
            _ => break,
        };
    }
    let t = g.tok(p);
    if t.kind() != k::IDENT {
        return t == tok(k::LP, 1);
    }
    let is_name = !matches!(g.tok(p + 1).kind(), k::PATH | k::LT | k::SHL);
    let is_known = matches!(
        t.payload(),
        s::BOOL
            | s::TCHAR
            | s::I8
            | s::I16
            | s::I32
            | s::I64
            | s::I128
            | s::U8
            | s::U16
            | s::U32
            | s::U64
            | s::U128
            | s::F32
            | s::F64
    );
    is_name && (is_known || matches!(g.name(t.payload()), "f16" | "f128"))
}
