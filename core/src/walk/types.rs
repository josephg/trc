//! Structs, enums, unions and `type`s.
use super::{items::Head, *};
use crate::{attr, definitions, lex::*};

impl Collect<'_> {
    /// A struct, an enum or a union, with the cursor at its name.
    pub(super) fn adt(&mut self, h: &Head) {
        let g = self.g;
        let name = self.ident();
        let lt = self.lifetimes();
        let generics = self.skip_generics();
        let may_have_where = generics.list != 0
            || self.t() == kw(s::WHERE)
            || self.t().kind() == k::LP && g.tok(self.p + self.t().payload() + 1) == kw(s::WHERE);
        let wh = if may_have_where { g.find_where(self.p) } else { 0 };
        self.skip_where();
        let id = AdtId::new(self.found.adts.len());
        let derives = h.attributes.derives();
        let open = if h.attributes.has(Attribute::NonExhaustive) {
            attr::OPEN
        } else {
            0
        };
        let mut a = Adt {
            kind: Form::Enum,
            lang: h.attributes.lang(),
            der: derives.others() | open,
            derive: derives.copy_and_clone(),
            gt: generics.list,
            np: self.g.lifes_of(lt).len() as u32 + generics.n,
            nl: self.g.lifes_of(lt).len() as u32,
            lt,
            wh,
            ..self.bare_adt(name, h.vis)
        };
        if h.word == s::ENUM {
            self.variants(h, id, &mut a);
        } else {
            self.fields(h, &mut a);
        }
        a.thin = self.thin(&a);
        // The name of a tuple or unit struct is also a value.
        let ctor = if matches!(a.kind, Form::Tuple | Form::Unit) {
            id.def()
        } else {
            Def::NONE
        };
        // In a piece a type has the number of its struct or enum: see `enter::Base::name`.
        self.define(name, mkdef(d::TYPE, id.bits()), ctor, h.vis, h.at);
        self.found.has_lone_copy |= a.derive == 1 << COPY.bits();
        self.found.adts.push(a);
    }
    /// `Adt::thin` of the struct or enum read last.
    fn thin(&self, a: &Adt) -> Thin {
        if a.repr & attr::TRANSPARENT != 0 {
            Thin::Transparent
        } else if a.is_enum() && a.nvariants == 2 && a.repr == 0 && self.has_fields(a) {
            Thin::LikeOption
        } else if a.is(La::BOX) {
            Thin::Box
        } else {
            Thin::No
        }
    }
    /// Has a variant of the enum read last fields?
    fn has_fields(&self, a: &Adt) -> bool {
        self.found.variants[a.variants.row()..].iter().any(|v| v.kind != Form::Unit)
    }
    /// A type `name`, whose fields are at the cursor, as long as no more is known of it.
    pub(super) fn bare_adt(&self, name: u32, vis: VisRef) -> Adt {
        Adt {
            module: self.m.in_row(),
            tok: self.p,
            variants: VariantId::new(self.found.variants.len()),
            vis: vis.in_row(),
            ..Adt::unit(name)
        }
    }
    /// The variants of enum `id`, which is `a`, with the cursor at the `{`.
    fn variants(&mut self, h: &Head, id: AdtId, a: &mut Adt) {
        if self.t().kind() != k::LC {
            crate::fail::syntax(self.p, "expected `{`");
        }
        self.blocks_in_types(h.start);
        let end = self.p + self.t().payload();
        self.p += 1;
        let derives_default = a.der >> DEFAULT & 1 != 0;
        let mut has_default = false;
        while self.p < end {
            let Some(variant) = self.variant(id, end, derives_default, &mut has_default) else {
                continue;
            };
            self.found.variants.push(variant);
            a.nvariants += 1;
        }
        self.p = end + 1;
        if derives_default && !has_default {
            fail(h.start, "`#[derive(Default)]` on enum with no `#[default]`");
        }
        if h.attributes.has_repr() {
            a.repr = attr::repr(self.g, h.first, &h.attributes, a);
        }
        let has_discriminants = self.found.variants[a.variants.row()..].iter().any(|v| v.tok != 0);
        if a.int_type().is_none() && self.has_fields(a) && has_discriminants {
            fail(
                a.tok - 1,
                "`#[repr(inttype)]` must be specified for enums with explicit discriminants and non-unit variants",
            );
        }
    }
    /// One variant of enum `adt`, which ends at `end`, and the comma behind it. `None`: a `cfg` cuts it out, or there
    /// are only attributes. `derives_default`: does the enum derive `Default`? `has_default`: which is noted here.
    fn variant(&mut self, adt: AdtId, end: u32, derives_default: bool, has_default: &mut bool) -> Option<Variant> {
        let g = self.g;
        let (at, mut attributes) = (self.p, Attributes::of_variant());
        if self.t() == k::HASH {
            (self.p, attributes) = variant_attrs(g, at);
        }
        if attributes.cut_out() {
            self.p = g.skip_variant(self.p);
            return None;
        }
        let dflt = attributes.has(Attribute::DefaultVariant);
        if dflt && !derives_default {
            fail(at, "cannot find attribute `default` in this scope: the enum does not derive `Default`");
        }
        if dflt && std::mem::replace(has_default, true) {
            fail(attr::default_at(g, at), "multiple declared defaults");
        }
        if self.p == end {
            return None;
        }
        if self.t() == kw(s::PUB) {
            definitions::no_visibility(g, self.p, definitions::OF_ENUM);
            self.vis();
        }
        let name = self.ident();
        let kind = match self.t().kind() {
            k::LP => Form::Tuple,
            k::LC => Form::Named,
            _ => Form::Unit,
        };
        if kind != Form::Unit {
            let fields = self.p;
            self.skip_group();
            self.blocks_in_types(fields);
        }
        // The discriminant.
        let mut tok = 0;
        if self.eat(k::EQ) {
            tok = self.p;
            self.p = g.skip_expr(tok);
            self.body(tok - 1, None);
        }
        if self.p != end && self.t() != k::COMMA {
            crate::fail::syntax(self.p, "expected one of `,` or `}`");
        }
        if dflt && kind != Form::Unit {
            fail(at, "the `#[default]` attribute may only be used on unit enum variants");
        }
        self.p += 1;
        Some(Variant {
            name,
            adt,
            disc: Told::new(0),
            fields: FieldId::default(),
            nfields: 0,
            tok,
            kind,
            state: Told::new(DiscIs::Unknown),
            dflt,
            open: attributes.has(Attribute::NonExhaustive),
        })
    }
    /// Skips the fields of a struct or union, which is `a`.
    fn fields(&mut self, h: &Head, a: &mut Adt) {
        let g = self.g;
        if h.is_union {
            self.may_be_union(h, a);
        }
        a.kind = match self.t().kind() {
            k::LC => Form::Named,
            k::LP => Form::Tuple,
            _ => Form::Unit,
        };
        if a.kind != Form::Unit {
            self.skip_group();
        }
        self.skip_where();
        if a.kind != Form::Named {
            self.want(k::SEMI, "`;`");
        }
        self.blocks_in_types(h.start);
        if h.attributes.has_repr() {
            a.repr = attr::repr(g, h.first, &h.attributes, a);
        }
        if h.attributes.has(Attribute::Fundamental) {
            a.repr |= attr::LIKEREF;
        }
        if h.is_union {
            if a.repr & attr::TRANSPARENT != 0 {
                g.needs(h.start, Feature::TransparentUnions);
            }
            a.repr |= attr::UNION;
            g.unions.store(true, Relaxed);
        }
    }
    /// Rejects what a struct may have and a union must not.
    fn may_be_union(&self, h: &Head, a: &Adt) {
        if self.t().kind() != k::LC {
            crate::fail::syntax(self.p, "expected `where`, or `{` after the name of a union");
        }
        // Only `Eq` may be derived. The top bit is no derive, see `attr::OPEN`.
        let others = a.der & 0b0111_1101;
        if others != 0 {
            let sym = self.g.syms.find(DERIVES[others.trailing_zeros() as usize].0).unwrap();
            fail(attr::derive_at(self.g, h.start, sym), "this trait cannot be derived for unions");
        }
    }
    /// `type name = ..;`, with the cursor at the name.
    pub(super) fn alias(&mut self, h: &Head) {
        let name = self.ident();
        let end = self.p;
        let lt = self.lifetimes();
        let generics = self.skip_generics();
        self.want_eq(end);
        let id = AliasId::new(self.found.aliases.len());
        let tok = self.p;
        self.found.aliases.push(Alias {
            said: 0,
            module: self.m.in_row(),
            tok,
            ty: Told::new(t::UNIT),
            state: Told::new(AliasIs::Unread),
            gt: generics.list,
            lt,
            np: self.g.lifes_of(lt).len() as u32 + generics.n,
            bad: Told::new(t::UNIT),
        });
        self.define(name, id.def(), Def::NONE, h.vis, h.at);
        self.skip_to_semi();
        self.blocks_in_types(h.start);
        if let Some(q) = (tok..self.p).find(|q| self.g.tok(*q) == kw(s::WHERE)) {
            fail(q, "where clauses are not allowed after the type for type aliases");
        }
    }
}
