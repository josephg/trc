//! The first line of what rustc says about a fault. rustc: `conflict_errors.rs`, `move_errors.rs`,
//! `mutability_errors.rs` and `describe_place` in `rustc_borrowck`.
use crate::types::Types;
use crate::{Fault, Fixed, Held, Lent, Use, What};
use derust_body::code::*;
use derust_body::door::Door;
use derust_body::items::{ConstId, Shape};
use derust_body::token::Symbol;
use derust_body::types::{kind, Ty, TyKind, Tys, TysAt};

/// What the door can't say: how things are called.
pub trait Names {
    /// A type as it is written.
    fn ty(&self, ty: Ty) -> String;
    /// The name of a static, without its path.
    fn static_(&self, id: ConstId) -> String;
}

pub fn words<W: Door>(door: &W, names: &dyn Names, code: &Code, fault: &Fault) -> String {
    let mut speaker = Speaker { door, types: Types::new(door), code, names };
    speaker.fault(fault)
}

struct Speaker<'a, W> {
    door: &'a W,
    types: Types<'a, W>,
    code: &'a Code,
    names: &'a dyn Names,
}

/// What a value without a name lies in, by the call that led there.
enum Source {
    Deref(Ty),
    Index(Ty),
}

impl<W: Door> Speaker<'_, W> {
    fn text(&self, name: Symbol) -> &str {
        self.door.text(name)
    }
    fn projs(&self, place: Place) -> &[Proj] {
        &self.code.projs[place.from as usize..][..place.len as usize]
    }
    fn fault(&mut self, fault: &Fault) -> String {
        let Fault { what, place, by_pattern, .. } = *fault;
        if let Some(words) = of_lifetimes(what) {
            return words;
        }
        let name = self.name(place);
        let named = |name: &Option<String>| name.as_ref().map_or(String::new(), |name| format!(": `{name}`"));
        let or_value = |name: &Option<String>| name.as_ref().map_or("value".to_string(), |name| format!("`{name}`"));
        let root = self.name(Place { len: 0, ..place });
        match what {
            What::NotSet { sometimes: false } => format!("used binding {} isn't initialized", or_value(&root)),
            What::NotSet { sometimes: true } => format!("used binding {} is possibly-uninitialized", or_value(&root)),
            What::PartOfNotSet { drops: false } => {
                format!("partially assigned binding {} isn't fully initialized", or_value(&root))
            }
            What::PartOfNotSet { drops: true } => {
                format!("assigned binding {} isn't fully initialized", or_value(&name))
            }
            What::Moved { by, partly } => {
                let by = match by {
                    Use::Use => "use",
                    Use::Borrow => "borrow",
                    Use::Part => "assign to part",
                    Use::PartOfDrop => "assign",
                };
                format!("{by} of {}moved value{}", if partly { "partially " } else { "" }, named(&name))
            }
            What::SetTwice { param: false } => format!("cannot assign twice to immutable variable {}", or_value(&name)),
            What::SetTwice { param: true } => format!("cannot assign to immutable argument {}", or_value(&name)),
            What::MovedOut(held) => self.moved_out(place, held, by_pattern),
            What::Assigned(fixed) => self.fixed("assign to", "", ", which", place, fixed),
            What::LentMut(fixed) => self.fixed("borrow", " as mutable", ", as it", place, fixed),
            What::UsedLent => format!("cannot use {} because it was mutably borrowed", or_value(&name)),
            What::LentTwice { now, before } => {
                let name = or_value(&name);
                let kind = |how| if how == Lent::Shared { "immutable" } else { "mutable" };
                match (now, before) {
                    (Lent::Mut, Lent::Mut) => format!("cannot borrow {name} as mutable more than once at a time"),
                    (Lent::Unique, Lent::Unique) => {
                        format!("two closures require unique access to {name} at the same time")
                    }
                    (Lent::Unique, _) => {
                        format!("closure requires unique access to {name} but it is already borrowed")
                    }
                    (now, Lent::Unique) => {
                        let now = kind(now);
                        format!("cannot borrow {name} as {now} because previous closure requires unique access")
                    }
                    (now, before) => {
                        let (now, before) = (kind(now), kind(before));
                        format!("cannot borrow {name} as {now} because it is also borrowed as {before}")
                    }
                }
            }
            What::MovedLent => format!("cannot move out of {} because it is borrowed", or_value(&name)),
            What::AssignedLent => format!("cannot assign to {} because it is borrowed", or_value(&name)),
            What::ContentLent => "borrow may still be in use when destructor runs".to_string(),
            What::DroppedLent => match &name {
                Some(name) => format!("`{name}` does not live long enough"),
                None => "borrowed value does not live long enough".to_string(),
            },
            What::TemporaryLent => "temporary value dropped while borrowed".to_string(),
            What::Returned { is_temporary: true } => "cannot return value referencing temporary value".to_string(),
            What::Returned { is_temporary: false } => {
                format!("cannot return reference to local variable {}", or_value(&root))
            }
            What::ClosureOutlives => {
                format!("closure may outlive the current function, but it borrows {}", or_value(&root))
            }
            What::TooShort
            | What::Nameless
            | What::Escapes { .. }
            | What::LeavesFnMut
            | What::NotGeneral
            | What::TypeTooShort { .. } => unreachable!("these name no place"),
        }
    }
    fn moved_out(&mut self, place: Place, held: Held, by_pattern: bool) -> String {
        let behind = match held {
            Held::Element(ty) => {
                let form = match kind(&self.types.terms, ty) {
                    TyKind::Slice(_) => "slice",
                    _ => "array",
                };
                return format!("cannot move out of type `{}`, a non-copy {form}", self.names.ty(ty));
            }
            Held::HasDrop(ty) => {
                return format!("cannot move out of type `{}`, which implements the `Drop` trait", self.names.ty(ty))
            }
            Held::Static => {
                let name = self.name(Place { len: 1, ..place }).unwrap_or_default();
                return format!("cannot move out of static item `{name}`");
            }
            Held::Captured(kind) => {
                let kind = if kind == ClosureKind::Fn { "Fn" } else { "FnMut" };
                let root = self.name(Place { len: 0, ..place }).unwrap_or_default();
                return match self.name(place) {
                    Some(part) if part != root => {
                        format!(
                            "cannot move out of `{part}`, as `{root}` is a captured variable in an `{kind}` closure"
                        )
                    }
                    _ => format!("cannot move out of `{root}`, a captured variable in an `{kind}` closure"),
                };
            }
            Held::Shared => "shared reference",
            Held::Unique => "mutable reference",
            Held::Raw { .. } => "raw pointer",
        };
        match (self.source(place), self.part(place, by_pattern)) {
            (Some(source), _) => format!("cannot move out of {}", self.source_text(source)),
            (None, Some(part)) => format!("cannot move out of {part} which is behind a {behind}"),
            (None, None) => format!("cannot move out of a {behind}"),
        }
    }
    /// The place with quotes. If a pattern takes it out of a variant, that variant, and fields without a name are not
    /// told.
    fn part(&mut self, place: Place, by_pattern: bool) -> Option<String> {
        if by_pattern && let Some(Proj::Field { variant, .. }) = self.projs(place).last().copied() {
            let whole = Place { len: place.len - 1, ..place };
            let ty = *self.way(whole)?.last()?;
            if let TyKind::Adt(adt, _) = kind(&self.types.terms, ty)
                && Door::adt(self.door, adt).is_enum
            {
                let variant = self.text(Door::adt(self.door, adt).variants[variant as usize].name).to_string();
                return Some(format!("`{}` as enum variant `{variant}`", self.name_before_field(whole)?));
            }
            let is_named = match kind(&self.types.terms, ty) {
                TyKind::Adt(adt, _) => Door::adt(self.door, adt).variants[0].shape == Shape::Named,
                _ => false,
            };
            if !is_named {
                return Some(format!("`{}`", self.name_before_field(whole)?));
            }
        }
        Some(format!("`{}`", self.name(place)?))
    }
    /// Whether a closure takes just this.
    fn is_capture(&self, place: Place) -> bool {
        let is_place = |capture: &Capture| {
            let taken = self.code.places[capture.place.index()];
            taken.local == place.local && self.projs(taken) == self.projs(place)
        };
        self.code.fns.iter().flat_map(|f| &f.captures).any(is_place)
    }
    fn source_text(&self, source: Source) -> String {
        match source {
            Source::Deref(ty) => {
                let short = match kind(&self.types.terms, ty) {
                    TyKind::Adt(adt, _) => self.text(Door::adt(self.door, adt).name),
                    _ => "",
                };
                match short {
                    "Rc" | "Arc" => format!("an `{short}`"),
                    _ => format!("dereference of `{}`", self.names.ty(ty)),
                }
            }
            Source::Index(ty) => format!("index of `{}`", self.names.ty(ty)),
        }
    }
    fn fixed(&mut self, verb: &str, end: &str, link: &str, place: Place, fixed: Fixed) -> String {
        let name = self.name(place);
        let root = self.name(Place { len: 0, ..place }).unwrap_or_default();
        let behind = match fixed {
            Fixed::Captured if !self.is_capture(place) => {
                let name = name.unwrap_or_default();
                return format!("cannot {verb} `{name}`{end}, as `Fn` closures cannot mutate their captured variables");
            }
            Fixed::NotMut | Fixed::Captured => {
                let why = match fixed {
                    Fixed::NotMut => "is not declared as mutable",
                    _ => "is a captured variable in a `Fn` closure",
                };
                let name = name.unwrap_or_default();
                let of = if name == root || self.is_capture(place) {
                    "it".to_string()
                } else {
                    format!("`{root}`")
                };
                return format!("cannot {verb} `{name}`{end}, as {of} {why}");
            }
            Fixed::Static => {
                let item = self.name(Place { len: 1, ..place }).unwrap_or_default();
                return match name {
                    Some(name) if name != item => {
                        format!("cannot {verb} `{name}`{end}, as `{item}` is an immutable static item")
                    }
                    _ => format!("cannot {verb} immutable static item `{item}`{end}"),
                };
            }
            Fixed::Shared => "`&` reference",
            Fixed::RawConst => "`*const` pointer",
        };
        match (self.source(place), name) {
            (Some(source), _) => {
                let text = self.source_text(source);
                let article = if text.starts_with("index") { "an " } else { "" };
                format!("cannot {verb} data in {article}{text}{end}")
            }
            (None, Some(name)) => format!("cannot {verb} `{name}`{end}{link} is behind a {behind}"),
            (None, None) => format!("cannot {verb} data in a {behind}{end}"),
        }
    }

    // ---- places

    /// As one would write it. `None`: it lies in a temporary.
    fn name(&mut self, place: Place) -> Option<String> {
        self.name_with(place, false)
    }
    /// The same if a field comes behind it: then nobody writes the last `*` either.
    fn name_before_field(&mut self, place: Place) -> Option<String> {
        self.name_with(place, true)
    }
    fn name_with(&mut self, place: Place, has_field: bool) -> Option<String> {
        let local = &self.code.locals[place.local.index()];
        let mut from = 0;
        let mut text = match local.name {
            Some(name) => self.text(name).to_string(),
            None => {
                // The address of a static lies in a temporary.
                let of_static = self.static_in(place.local)?;
                from = 1;
                (place.len > 0).then_some(of_static)?
            }
        };
        let projs = self.projs(place).to_vec();
        let types = self.way(place)?;
        // Before a field or an element nobody writes the `*`.
        let last = projs.iter().rposition(|proj| *proj != Proj::Deref).unwrap_or(0);
        let written = if has_field { projs.len() } else { last };
        let mut stars = 0;
        for (n, proj) in projs.iter().enumerate().skip(from) {
            match *proj {
                Proj::Deref if n < written => {}
                Proj::Deref => stars += 1,
                Proj::Field { variant, field } => match kind(&self.types.terms, types[n]) {
                    TyKind::Adt(adt, _) if !Door::adt(self.door, adt).is_enum => {
                        let field = &Door::adt(self.door, adt).variants[variant as usize].fields[field as usize];
                        text = format!("{text}.{}", self.text(field.name))
                    }
                    _ => text = format!("{text}.{field}"),
                },
                Proj::Index(op) => {
                    let by = self.index_name(place, op).unwrap_or("_".to_string());
                    text = format!("{text}[{by}]")
                }
                Proj::At { .. } | Proj::Sub { .. } => text.push_str("[..]"),
            }
        }
        Some(format!("{}{text}", "*".repeat(stars)))
    }
    fn index_name(&self, of: Place, op: Operand) -> Option<String> {
        let f = &self.code.fns[self.code.locals[of.local.index()].owner.index()];
        let inst = f.insts.get(op.inst()?.index())?;
        let View::Copy(place) = Operand::of_bits(inst.a).view() else {
            return None;
        };
        let place = self.code.places[place.index()];
        let name = self.code.locals[place.local.index()]
            .name
            .filter(|_| inst.op == Op::Use && place.len == 0)?;
        Some(self.text(name).to_string())
    }
    /// The instruction whose result lies in a temporary, or its constant.
    fn stored(&self, local: LocalId) -> Option<(&FnCode, Operand)> {
        let f = &self.code.fns[self.code.locals[local.index()].owner.index()];
        let is_ours = |place: Place| place.local == local && place.len == 0;
        let is_store = |inst: &&Inst| inst.op == Op::Store && is_ours(self.code.places[inst.a as usize]);
        Some((f, Operand::of_bits(f.insts.iter().find(is_store)?.b)))
    }
    fn static_in(&self, local: LocalId) -> Option<String> {
        let (_, op) = self.stored(local)?;
        let View::Const(at) = op.view() else {
            return None;
        };
        let Const::Item(id, _) = self.code.consts[at.index()].1 else {
            return None;
        };
        self.door.const_(id).is_static.then(|| self.names.static_(id))
    }
    /// If the place is what a call of `deref` or `index` has led to: of what type.
    fn source(&self, place: Place) -> Option<Source> {
        if self.code.locals[place.local.index()].name.is_some() || self.projs(place).first() != Some(&Proj::Deref) {
            return None;
        }
        let (f, op) = self.stored(place.local)?;
        let inst = f.insts[op.inst()?.index()];
        if inst.op != Op::Call {
            return None;
        }
        let Callee::Fn { id, args: Tys { at: TysAt::List(at), .. }, .. } = self.code.callees[inst.b as usize] else {
            return None;
        };
        let lang = Door::lang(self.door);
        let is_of = |of| Door::trait_(self.door, of).fns.iter().any(|(_, f)| *f == id);
        // Only fns of these traits are sure to have one.
        let of = || self.code.tys[at as usize];
        if is_of(lang.deref) || is_of(lang.deref_mut) {
            Some(Source::Deref(of().term()))
        } else if is_of(lang.index) || is_of(lang.index_mut) {
            Some(Source::Index(of().term()))
        } else {
            None
        }
    }
    /// The type of the variable, then one behind each step of the way. Associated types in fields stay as they are:
    /// behind them nothing has a name.
    fn way(&mut self, place: Place) -> Option<Vec<Ty>> {
        let mut ty = self.code.locals[place.local.index()].ty.term();
        let mut all = vec![ty];
        for proj in self.projs(place).to_vec() {
            ty = match (kind(&self.types.terms, ty), proj) {
                (TyKind::Ref { to, .. } | TyKind::Ptr { to, .. }, Proj::Deref) => to,
                (TyKind::Adt(..), Proj::Deref) => self.types.terms.child(ty, 0),
                (TyKind::Tuple(_), Proj::Field { field, .. }) => self.types.terms.child(ty, field as usize),
                (TyKind::Adt(..), Proj::Field { variant, field }) => self.types.field(ty, variant, field)?,
                (TyKind::Array(of, _) | TyKind::Slice(of), Proj::Index(_) | Proj::At { .. }) => of,
                (_, Proj::Sub { .. }) => ty,
                _ => return None,
            };
            all.push(ty)
        }
        Some(all)
    }
}

/// What is wrong with lifetimes alone. The names of these are not told yet.
fn of_lifetimes(what: What) -> Option<String> {
    Some(match what {
        What::TooShort => "lifetime may not live long enough".to_string(),
        What::Nameless => "explicit lifetime required in the type of a parameter".to_string(),
        What::Escapes { closure } => {
            format!("borrowed data escapes outside of {}", if closure { "closure" } else { "function" })
        }
        What::LeavesFnMut => "captured variable cannot escape `FnMut` closure body".to_string(),
        What::NotGeneral => "mismatched types".to_string(),
        What::TypeTooShort { .. } => "a type parameter may not live long enough".to_string(),
        _ => return None,
    })
}
