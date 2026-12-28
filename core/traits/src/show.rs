//! Terms as text, for traces and tests.
use crate::{ids::*, term::*, terms::Terms};

pub(crate) struct Show<'a, 'w> {
    pub terms: &'a Terms<'w>,
    pub name: &'a dyn Fn(Item) -> String,
}

impl Show<'_, '_> {
    /// The last part of a path.
    fn short(&self, item: Item) -> String {
        let name = (self.name)(item);
        name.rsplit("::").next().unwrap_or_default().to_string()
    }
    fn applied(&self, item: Item, arguments: &[String]) -> String {
        if arguments.is_empty() {
            self.short(item)
        } else {
            format!("{}<{}>", self.short(item), arguments.join(", "))
        }
    }
    pub fn term(&self, term: Term) -> String {
        let children: Vec<String> = self.terms.children(term).iter().map(|&t| self.term(t)).collect();
        let all = |item| self.applied(item, &children);
        match self.terms.kind(term) {
            Kind::Erased => "'_".into(),
            Kind::Static => "'static".into(),
            Kind::Named(i) => format!("'r{i}"),
            Kind::LifetimeVar(i) => format!("'?{i}"),
            Kind::Bound(depth, i) => format!("'^{depth}.{i}"),
            Kind::Placeholder(i) => format!("'!{i}"),
            Kind::Primitive(p) => p.name().into(),
            Kind::Adt(id) => all(Item::Adt(id)),
            Kind::Foreign(id) => all(Item::Foreign(id)),
            Kind::Function(id) => all(Item::Function(id)),
            Kind::Closure(id) => all(Item::Closure(id)),
            Kind::AsyncClosure(id) => all(Item::AsyncClosure(id)),
            Kind::Coroutine(id) | Kind::Witness(id) => all(Item::Coroutine(id)),
            Kind::Array => format!("[{}; {}]", children[0], children[1]),
            Kind::Slice => format!("[{}]", children[0]),
            Kind::Ref(Mutability::Not) => format!("&{} {}", children[0], children[1]),
            Kind::Ref(Mutability::Mut) => format!("&{} mut {}", children[0], children[1]),
            Kind::Pointer(Mutability::Not) => format!("*const {}", children[0]),
            Kind::Pointer(Mutability::Mut) => format!("*mut {}", children[0]),
            Kind::Tuple => format!("({})", children.join(", ")),
            Kind::FnPointer(..) => match children.split_last() {
                Some((output, inputs)) => format!("fn({}) -> {output}", inputs.join(", ")),
                None => "fn".into(),
            },
            Kind::Dyn => format!("dyn {}", children[1..].join(" + ")),
            Kind::DynTrait(id, _) => all(Item::Trait(id)),
            Kind::DynAuto(id) => self.short(Item::Trait(id)),
            Kind::DynAssoc(id, _) => match children.split_last() {
                Some((value, arguments)) => format!("{} == {value}", self.applied(Item::Assoc(id), arguments)),
                None => self.short(Item::Assoc(id)),
            },
            Kind::Assoc(id) => match children.split_first() {
                Some((me, others)) => format!("<{me} as _<{}>>::{}", others.join(", "), self.short(Item::Assoc(id))),
                None => self.short(Item::Assoc(id)),
            },
            Kind::Opaque(id) => format!("impl {}", all(Item::Opaque(id))),
            Kind::Param(i) => format!("P{i}"),
            Kind::TypeVar(i) => format!("?{i}"),
            Kind::IntVar(i) => format!("?int{i}"),
            Kind::FloatVar(i) => format!("?float{i}"),
            Kind::ConstVar(i) => format!("?const{i}"),
            Kind::Value(text) => self.terms.global.text_of(text).split('/').next().unwrap_or_default().into(),
            Kind::Trait(id) => format!("{}: {}", children[0], self.applied(Item::Trait(id), &children[1..])),
            Kind::NotTrait(id) => format!("{}: !{}", children[0], self.applied(Item::Trait(id), &children[1..])),
            Kind::Equal => format!("{} == {}", children[0], children[1]),
            Kind::Subtype => format!("{} <: {}", children[0], children[1]),
            Kind::ForAll(_) => format!("for<..> {}", children[0]),
            Kind::WellFormed => format!("wf {}", children[0]),
            kind => format!("{kind:?}({})", children.join(", ")),
        }
    }
}
