//! `extern "C" fn` and the items in `extern` blocks.
use super::{fns::BodyIs, items::Head, *};
use crate::{attr, definitions, lex::*, mac::syntax::Around};

/// What an `extern` block says of all that is in it.
#[derive(Clone, Copy)]
struct Block {
    /// `unsafe extern`: its items may say `safe` or `unsafe`.
    is_unsafe: bool,
    /// `FnMark::Win` or `FnMark::RustBlock`
    marks: FnMarks,
    /// `FoundFn::abi`
    abi: u8,
}

impl Collect<'_> {
    /// `extern "C" fn` or `extern "C" { .. }`, both also `unsafe`.
    pub(super) fn extern_item(&mut self, h: &Head) {
        let g = self.g;
        let is_unsafe = h.word == s::UNSAFE;
        self.eat(kw(s::EXTERN));
        let word = self.p;
        let is_win = g.is_win(word);
        let (behind, is_c) = g.abi(word);
        self.p = behind;
        if h.is_const_fn && self.t() != kw(s::FN) {
            crate::fail::syntax(self.p, "expected `fn`");
        }
        let mut marks = FnMarks::default();
        marks.add_if(is_c && is_win, FnMark::Win);
        if self.eat(kw(s::FN)) {
            marks.add_if(is_c, FnMark::C);
            marks.add_if(is_unsafe, FnMark::Unsafe);
            marks.add_if(is_unsafe && h.attributes.has(Attribute::Intrinsic), FnMark::Intrinsic);
            return self.fn_item(h, BodyIs::Needed, marks);
        }
        if g.tok(h.start) == kw(s::PUB) {
            definitions::no_visibility(g, h.start, definitions::OF_FOREIGN);
        }
        if !is_unsafe && g.edition_of(h.at - 1) >= "2024" {
            CompileError::new(h.at - 1, "extern blocks must be unsafe")
                .label("help: needs `unsafe` before the extern keyword: `unsafe`")
                .marking(crate::marks::Extent::Item)
                .raise();
        }
        if g.target.arch == crate::target::Arch::Wasm32 {
            self.imports_from = attr::import_module(g, &h.attributes);
        }
        marks.add_if(!is_c, FnMark::RustBlock);
        let block = Block { is_unsafe, marks, abi: (g.abi_no(word) / 8) as u8 };
        self.block(h.first, |c, end| c.foreign_items(end, block));
        self.imports_from = None;
    }
    /// False: the block must wait for a macro.
    fn foreign_items(&mut self, end: u32, block: Block) -> bool {
        while self.p < end {
            let first = self.p;
            let attributes = self.attributes();
            if attributes.cut_out() {
                self.p = self.cut_out(self.p, Around::Extern);
                continue;
            }
            if self.name_waits(&attributes) {
                return false;
            }
            if attributes.foreign() {
                if !self.foreign_in(first, &mut |c, e| c.foreign_items(e, block)) {
                    return false;
                }
                continue;
            }
            if (self.t().kind() != k::KW || self.g.tok(self.p + 1) == k::PATH)
                && !self.at_safe()
                && at_mac(self.g, self.p)
            {
                if !self.mac_in(&attributes, &mut |c, e| c.foreign_items(e, block)) {
                    return false;
                }
                continue;
            }
            self.foreign_item(&attributes, block);
        }
        true
    }
    fn foreign_item(&mut self, attributes: &Attributes, block: Block) {
        let vis = self.vis();
        let is_safe = self.at_safe();
        if self.t() == kw(s::UNSAFE) || is_safe {
            if !block.is_unsafe {
                fail(self.p, "items in `extern` blocks without an `unsafe` qualifier cannot have safety qualifiers");
            }
            self.p += 1;
        }
        if self.eat(kw(s::STATIC)) {
            return self.foreign_static(attributes, vis, is_safe);
        }
        if self.t() == kw(s::TYPE) {
            return self.foreign_type(vis);
        }
        if self.t() == kw(s::CONST)
            && matches!(self.g.tok(self.p + 1), t if t.kind() == k::IDENT || t == kw(s::UNDERSCORE))
        {
            fail(self.p + 1, "extern items cannot be `const`");
        }
        self.no_item();
        self.want(kw(s::FN), "`fn`");
        self.foreign_fn(attributes, block, vis, is_safe);
    }
    /// At `safe fn` or `safe static`?
    fn at_safe(&self) -> bool {
        self.t().kind() == k::IDENT
            && matches!(self.g.tok(self.p + 1), x if x == kw(s::FN) || x == kw(s::STATIC))
            && self.g.name(self.t().payload()) == "safe"
    }
    /// The linker gets the name of an item in an `extern` block, which is at `p`.
    fn plain_name(&self, p: u32, name: u32) {
        if !self.g.name(name).is_ascii() {
            fail(p, "items in `extern` blocks cannot use non-ascii identifiers");
        }
    }
    /// With the cursor at its name.
    fn foreign_fn(&mut self, attributes: &Attributes, block: Block, vis: VisRef, is_safe: bool) {
        let g = self.g;
        let head = self.fn_head(attributes);
        let (at, name) = (head.at, head.name);
        if head.generics.n != 0 {
            fail(at, "foreign items may not have type parameters");
        }
        let sig = self.parameters();
        loop {
            match self.t().kind() {
                k::SEMI => break,
                k::LC if self.at_body() => fail(at, "incorrect function inside `extern` block"),
                k::LP | k::LB | k::LC => self.skip_group(),
                k::EOF => crate::fail::syntax(self.p, "expected `;`"),
                _ => self.p += 1,
            }
        }
        self.blocks_in_types(at);
        self.p += 1;
        let f = self.add_fn(head, sig, None);
        self.plain_name(at, name);
        if g.name(name).starts_with("__enzyme_") {
            g.gate(at, "link_enzyme_intrinsics");
        }
        let found = &mut self.found.fns[f.row()];
        found.abi = block.abi;
        found.marks.add_all(block.marks);
        found.marks.add_if(!is_safe, FnMark::Unsafe);
        found.marks.add_if(attributes.has(Attribute::TrackCaller), FnMark::TrackCaller);
        self.symbol(attributes, f.into(), true);
        if let Some(module) = self.imports_from {
            self.import_from(module, f, name);
        }
        self.define(name, Def::NONE, f.def(), vis, at);
    }
    /// With the cursor behind the `static`.
    fn foreign_static(&mut self, attributes: &Attributes, vis: VisRef, is_safe: bool) {
        let is_mut = self.eat(kw(s::MUT));
        let at = self.p;
        let is_weak = attributes.has(Attribute::ExternWeak);
        let c = self.konst(FoundConstKind::Foreign { is_mut, is_safe, is_weak });
        let name = self.found.consts[c.row()].name;
        self.plain_name(at, name);
        self.symbol(attributes, c.into(), true);
        self.define(name, Def::NONE, c.def(), vis, at);
    }
    /// `type T;`: a struct without fields, but nothing that needs its size may use it.
    #[cold]
    fn foreign_type(&mut self, vis: VisRef) {
        self.g.needs(self.p, Feature::ExternTypes);
        self.p += 1;
        let at = self.p;
        let name = self.ident();
        self.plain_name(at, name);
        match self.t().kind() {
            k::LT => fail(self.p, "`type`s inside `extern` blocks cannot have generic parameters"),
            k::COLON => fail(self.p, "bounds on `type`s in `extern` blocks have no effect"),
            k::EQ => fail(self.p, "incorrect `type` inside `extern` block"),
            _ if self.t() == kw(s::WHERE) => fail(self.p, "`type`s inside `extern` blocks cannot have `where` clauses"),
            _ => {}
        }
        let id = AdtId::new(self.found.adts.len());
        self.define(name, mkdef(d::TYPE, id.bits()), Def::NONE, vis, at);
        let a = Adt { repr: attr::FOREIGN, ..self.bare_adt(name, vis) };
        self.found.adts.push(a);
        self.want(k::SEMI, "`;`");
    }
}
