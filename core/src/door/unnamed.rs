//! Why a name means nothing where it stands: only asked when that is an error.
use super::*;
use crate::lex::Token as _;
use derust_body::problem::Wrong;

/// The item whose text is around a token: where its keyword stands.
#[derive(Clone, Copy)]
struct Item {
    word: u32,
    kind: u32,
}

impl G {
    /// `module`: the name was looked for in this one, and else where `from` is. `at`: the place of the name. What rustc
    /// says of names is in `rustc_resolve/src/diagnostics.rs` and `ident.rs`, `validate_res_from_ribs`.
    pub(super) fn why_nothing_is_named(
        &self,
        from: Option<bi::ScopeId>,
        module: Option<ModuleId>,
        at: u32,
        space: Space,
        name: Symbol,
    ) -> Wrong {
        let Some(sym) = tokens::old(name) else { return Wrong::NoSuchName };
        let ns = space as usize;
        let around = from.map(|from| self.scope(from).module);
        let Some(first) = module.map(|m| ModId::at(m.0)).or(around) else { return Wrong::NoSuchName };
        // Several globs may give it.
        let blocks = |m: &ModId| (module.is_none() && self.modules[*m].block).then(|| self.modules[*m].parent);
        let modules = || std::iter::successors(Some(first), blocks);
        if let Some(there) = modules().find(|m| self.lookup(*m, sym, ns).is_some()) {
            return if self.gives_several(there, sym, ns) { Wrong::AmbiguousName } else { Wrong::PrivateItem };
        }
        if module.is_none() && at != 0 {
            let at = if at >= crate::X0 { self.srcpos(at) } else { at };
            if let Some(wrong) = self.of_other_item(at, sym, space) {
                return wrong;
            }
        }
        let other = if space == Space::Types { Space::Values } else { Space::Types };
        let is_there = |space: Space| match (module, from) {
            (Some(module), _) => bi_within(self, from, module, space, name),
            (None, Some(from)) => Door::name(self, from, space, name).is_some(),
            (None, None) => false,
        };
        match space {
            Space::Values if is_there(other) => Wrong::OnlyType,
            Space::Types if is_there(other) => Wrong::OnlyValue,
            _ => Wrong::NoSuchName,
        }
    }
    /// What `Self` constructs in an item within a fn of an impl that has no parameters. The type can't be named there,
    /// but rustc still takes its constructor, with a warning (`self_constructor_from_outer_item`).
    #[cold]
    pub(super) fn outer_constructor(&self, from: bi::ScopeId) -> Option<bi::Def> {
        let numbers::ScopeRow::Body(body) = numbers::scope_row(from) else { return None };
        let around = self.items_around(self.srcpos(Door::body(self, body).toks.start));
        let word = around.iter().find(|item| item.kind == kw(s::IMPL))?.word;
        let of = self.impls.all().iter().filter(|im| im.ty_tok > word).min_by_key(|im| im.ty_tok)?;
        let header = self.header_of_impl(of.written.get()?);
        header.me.filter(|_| header.kinds.is_empty()).map(bi::Def::SelfCtor)
    }
    /// The items around `at`, from the inside.
    fn items_around(&self, at: u32) -> Vec<Item> {
        let words = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::TYPE, s::CONST, s::STATIC];
        let (mut found, mut q) = (vec![], at);
        while q > 1 {
            // The head of what stands here, or of what has the bracket here.
            let begins = |q: &u32| matches!(self.tok(*q - 1).kind(), k::SEMI | k::LC | k::RC | k::EOF);
            let mut start = q;
            while start > 1 && !begins(&start) {
                let is_end = matches!(self.tok(start - 1).kind(), k::RP | k::RB);
                start = if is_end { crate::attr::open_of(self, start - 1) } else { start - 1 };
            }
            // `const fn` is a fn, and `fn` in a type has no name.
            let is_item = |q: &u32| {
                let is_word = words.iter().any(|word| self.tok(*q) == kw(*word)) || self.tok(*q) == crate::lex::UNI;
                let has_name = self.tok(*q + 1).kind() == k::IDENT || self.tok(*q) == kw(s::IMPL);
                is_word && has_name && !matches!(self.tok(*q - 1).kind(), k::COLON | k::LT | k::COMMA | k::ARROW | k::EQ)
            };
            if let Some(word) = (start..q.max(start + 1)).find(is_item) {
                found.push(Item { word, kind: self.tok(word) });
            }
            let open = crate::around::opener(self, start);
            if open == 0 || self.tok(open).kind() == k::EOF {
                break;
            }
            q = open;
        }
        found
    }
    fn has_param(&self, item: Item, sym: u32) -> bool {
        let list = item.word + 1 + u32::from(item.kind != kw(s::IMPL));
        if self.tok(list) != k::LT {
            return false;
        }
        let end = self.skip_angles(list);
        let begins = |q: &u32| {
            let before = self.tok(*q - 1);
            before == k::LT || before == k::COMMA || before == kw(s::CONST)
        };
        (list + 1..end).any(|q| self.tok(q) == crate::lex::tok(k::IDENT, sym) && begins(&q))
    }
    /// It is a parameter or a variable of an item around that at `at`, which that one can't name.
    fn of_other_item(&self, at: u32, sym: u32, space: Space) -> Option<Wrong> {
        let items = self.items_around(at);
        // What stands in an impl or trait has the parameters of that, too.
        let is_member = |item: &Item| item.kind == kw(s::IMPL) || item.kind == kw(s::TRAIT);
        let own = 1 + usize::from(items.get(1).is_some_and(is_member) && !items.first().is_some_and(is_member));
        if let Some(level) = items.iter().position(|item| self.has_param(*item, sym)) {
            return Some(if level < own { Wrong::GenericInConst } else { Wrong::OuterGeneric });
        }
        // No type is a variable.
        if space == Space::Types {
            return None;
        }
        let name = self.name(sym);
        if crate::helps::variable(self, at, name).is_some() {
            return Some(Wrong::VariableInConstant);
        }
        for (n, item) in items.iter().enumerate() {
            if crate::helps::variable(self, item.word, name).is_some() {
                let is_fn = items[..=n].iter().any(|item| item.kind == kw(s::FN));
                return Some(if is_fn { Wrong::VariableInItem } else { Wrong::VariableInConstant });
            }
        }
        None
    }
}
fn bi_within(g: &G, from: Option<bi::ScopeId>, module: ModuleId, space: Space, name: Symbol) -> bool {
    Door::within(g, from, module, space, name).is_some()
}
