//! What attributes say of items to the linker, and `global_asm!`.
use super::*;
use crate::{attr, lex::*, linknames};

impl Collect<'_> {
    /// Notes the name for the linker of `item`, if the attributes give one. `is_foreign`: it is in an `extern` block.
    #[inline]
    pub(super) fn symbol(&mut self, attributes: &Attributes, item: LinkedBits, is_foreign: bool) {
        if attributes.has_symbol() {
            self.note_symbol(attributes, item, is_foreign);
        }
    }
    #[cold]
    fn note_symbol(&mut self, attributes: &Attributes, item: LinkedBits, is_foreign: bool) {
        let g = self.g;
        if let Some(f) = item.as_fn() {
            if g.name(self.found.fns[f.row()].name) == "global_asm_" {
                return self.global_asm(f);
            }
        }
        let name = attr::symbol(g, attributes, is_foreign, &mut |q| {
            if self.in_chunk() {
                return None;
            }
            let mut text = vec![];
            self.expander().piece(q, true, &mut text);
            Some(quoted(g, &text))
        });
        if let Some(name) = name {
            self.found.exports.push(Export { item, name });
        }
    }
    /// Fn `f` stands for a `global_asm!`. Each symbol that its text gives to others needs a fn of its own, whose code
    /// is the whole text, entered at that label.
    #[cold]
    fn global_asm(&mut self, f: FnId) {
        if self.in_chunk() {
            return;
        }
        let g = self.g;
        // `{ builtin # global_asm(..) }`
        let open = self.found.fns[f.row()].body.expect("a `global_asm!` has a body") + 4;
        let end = open + g.tok(open).payload();
        let x = self.expander();
        let mut q = open + 1;
        let mut text = vec![];
        while q < end && matches!(g.tok(q).kind(), k::STR | k::MACID | k::NTO) {
            text.push(b'\n');
            q = x.piece(q, false, &mut text) + 1;
        }
        let names = crate::asm::globals(&String::from_utf8_lossy(&text));
        if names.is_empty() {
            return;
        }
        let operands = symbol_operands(g, q, end);
        let is_mac = g.target.os == "macos";
        for (i, name) in names.iter().enumerate() {
            let name = match name.strip_prefix('{').and_then(|name| name.strip_suffix('}')) {
                Some(operand) => {
                    let operand = if operand.is_empty() { "0" } else { operand };
                    let Some((_, symbol)) = operands.iter().find(|x| x.0 == operand) else {
                        continue;
                    };
                    symbol
                }
                None if is_mac => name.strip_prefix('_').unwrap_or(name),
                None => name,
            };
            let own = if i == 0 {
                f
            } else {
                self.found.fns.push(self.found.fns[f.row()]);
                FnId::new(self.found.fns.len() - 1)
            };
            let name = quoted(g, name.as_bytes());
            self.found.exports.push(Export { item: own.into(), name });
        }
    }
    /// Notes if static `c` is the global allocator, or in a section that may matter.
    pub(super) fn special(&mut self, attributes: &Attributes, c: ConstId) {
        let item = c.into();
        if attributes.has(Attribute::GlobalAllocator) {
            self.found.exports.push(Export { item, name: linknames::ALLOCATOR });
        }
        if let Some(section) = attributes.section() {
            let name = linknames::early_rank(self.g, section);
            self.found.exports.push(Export { item, name });
        }
    }
    /// Fn `f`, called `name`, is one of module `from` on wasm: both are its name for the linker, with a zero between
    /// them.
    #[cold]
    pub(super) fn import_from(&mut self, from: u32, f: FnId, name: u32) {
        let g = self.g;
        let item = LinkedBits::from(f);
        // What an attribute calls it, which was noted just now.
        let given = self.found.exports.pop_if(|last| last.item == item);
        let mut text = str_bytes(g.lit(from), 0).to_vec();
        text.push(0);
        match given.filter(|given| given.name != NONE) {
            Some(given) => text.extend(&str_bytes(g.lit(given.name), 0)[..]),
            None => text.extend(g.name(name).as_bytes()),
        }
        let name = quoted(g, &text);
        self.found.exports.push(Export { item, name });
    }
}

/// A string literal that has this text.
fn quoted(g: &G, text: &[u8]) -> u32 {
    g.new_text(format!("{:?}", String::from_utf8_lossy(text)).as_bytes())
}
/// The arguments at `q..end` of a `global_asm!`, behind its text, that are a `sym`: a name or a number, and the last
/// name of the path behind `sym`.
fn symbol_operands(g: &G, mut q: u32, end: u32) -> Vec<(String, &str)> {
    let name_at = |q: u32| (g.tok(q).kind() == k::IDENT).then(|| g.name(g.tok(q).payload()));
    let (mut operands, mut unnamed) = (vec![], 0);
    while q < end {
        let own = if g.tok(q + 1) == k::EQ {
            q += 2;
            g.name(g.tok(q - 2).payload()).to_string()
        } else {
            unnamed += 1;
            (unnamed - 1).to_string()
        };
        let is_sym = name_at(q) == Some("sym");
        while q < end && g.tok(q) != k::COMMA {
            q += if matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                g.tok(q).payload() + 1
            } else {
                1
            };
        }
        if let Some(symbol) = name_at(q - 1).filter(|_| is_sym) {
            operands.push((own, symbol));
        }
        q += 1;
    }
    operands
}
